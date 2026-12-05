//! Idempotent, transactional settlement of completed recruitment rankings.
use crate::storage::WriteError;
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};

/// Settle one closed period, or return false if already settled, not due, or a
/// winning player's mailbox is full. All mail and notifications share the lock.
pub fn settle_one(
    db: &mut Connection,
    name: &str,
    period: &str,
    now: i64,
) -> Result<bool, WriteError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ranking:Option<String>=tx.query_row("SELECT ranking FROM recruit_periods WHERE name=?1 AND period=?2 AND settled=0 AND end<=?3",params![name,period,now],|r|r.get(0)).optional()?;
    let Some(ranking) = ranking else {
        return Ok(false);
    };
    let ranking: Value = serde_json::from_str(&ranking)?;
    let rules = ranking.as_array().ok_or(WriteError::Rejected)?;
    let mut stmt=tx.prepare("SELECT s.player,s.score,p.data FROM recruit_scores s JOIN players p ON p.id=s.player WHERE s.name=?1 AND s.period=?2 ORDER BY s.score DESC,s.player")?;
    let rows = stmt
        .query_map(params![name, period], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut people = Vec::new();
    for (id, score, raw) in rows {
        let player: Value = serde_json::from_str(&raw)?;
        if player["isBan"] != true {
            people.push((id, score, player));
        }
    }
    let participants = people.len();
    let mut awards = Vec::new();
    for (i, (id, score, player)) in people.into_iter().enumerate() {
        let rank = (i + 1) as i64;
        let mut reward = None;
        for rule in rules {
            let first = rule["rankBegin"].as_i64().ok_or(WriteError::Rejected)?;
            let last = rule["rankEnd"].as_i64().ok_or(WriteError::Rejected)?;
            let limit = rule["limit"].as_i64().ok_or(WriteError::Rejected)?;
            if first <= rank && rank <= last && score >= limit {
                reward = Some(
                    rule["rewards"]
                        .as_array()
                        .ok_or(WriteError::Rejected)?
                        .clone(),
                );
                break;
            }
        }
        if let Some(items) = reward {
            let mails = player["extra"]["mails"]
                .as_array()
                .ok_or(WriteError::Rejected)?;
            if mails.len() >= 200 {
                return Ok(false);
            }
            awards.push((id, score, rank, player, items));
        }
    }
    let count = awards.len();
    for (id, score, rank, mut player, items) in awards {
        let account = player["userId"].as_i64().ok_or(WriteError::Rejected)?;
        let mut bytes = [0u8; 12];
        OsRng.fill_bytes(&mut bytes);
        let mail = json!({"_id":hex::encode(bytes),"senderId":0,"senderName":"Hệ thống","title":format!("Chiêu mộ · BXH #{rank}"),"body":format!("Điểm: {score} · Kết toán server riêng"),"status":1,"isSys":true,"dropList":items,"ctime":now.checked_mul(1000).ok_or(WriteError::Rejected)?});
        player["extra"]["mails"]
            .as_array_mut()
            .ok_or(WriteError::Rejected)?
            .push(mail.clone());
        if tx.execute(
            "UPDATE players SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&player)?, id],
        )? != 1
        {
            return Err(WriteError::Rejected);
        }
        tx.execute(
            "INSERT INTO notifications(account,event,data) VALUES(?1,'onNewMail',?2)",
            params![account, json!({"mail":mail}).to_string()],
        )?;
    }
    tx.execute(
        "UPDATE recruit_periods SET settled=1 WHERE name=?1 AND period=?2 AND settled=0",
        params![name, period],
    )?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'recruit_settlement',?2)",
        params![
            now,
            json!({"name":name,"period":period,"participants":participants,"mails":count})
                .to_string()
        ],
    )?;
    tx.commit()?;
    Ok(true)
}
pub fn settle_due(db: &mut Connection, now: i64) -> Result<usize, WriteError> {
    let mut stmt=db.prepare("SELECT name,period FROM recruit_periods WHERE settled=0 AND end<=?1 ORDER BY end,name,period")?;
    let periods = stmt
        .query_map([now], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut count = 0;
    for (name, period) in periods {
        if settle_one(db, &name, &period, now)? {
            count += 1;
        }
    }
    Ok(count)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT);CREATE TABLE recruit_periods(name TEXT,period TEXT,end INTEGER,ranking TEXT,settled INTEGER DEFAULT 0,PRIMARY KEY(name,period));CREATE TABLE recruit_scores(name TEXT,period TEXT,player INTEGER,score INTEGER,PRIMARY KEY(name,period,player));CREATE TABLE notifications(account INTEGER,event TEXT,data TEXT);CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT);").unwrap();
        db
    }
    fn insert(db: &Connection, id: i64, ban: bool, count: usize) {
        let p = json!({"id":id,"userId":id+10,"isBan":ban,"extra":{"mails":vec![json!({});count]}});
        db.execute(
            "INSERT INTO players VALUES(?1,?2)",
            params![id, p.to_string()],
        )
        .unwrap();
    }
    #[test]
    fn awards_are_ordered_idempotent_and_retry_when_mailbox_full() {
        let mut db = setup();
        insert(&db, 1, false, 0);
        insert(&db, 2, false, 200);
        insert(&db, 3, true, 0);
        let ranking = json!([{"rankBegin":1,"rankEnd":1,"limit":100,"rewards":[{"entityId":102,"count":20,"extra":{}}]},{"rankBegin":2,"rankEnd":2,"limit":100,"rewards":[{"entityId":102,"count":10,"extra":{}}]}]);
        db.execute(
            "INSERT INTO recruit_periods VALUES('scorePoint2','cycle',100,?1,0)",
            [ranking.to_string()],
        )
        .unwrap();
        db.execute_batch("INSERT INTO recruit_scores VALUES('scorePoint2','cycle',1,150),('scorePoint2','cycle',2,150),('scorePoint2','cycle',3,1000);").unwrap();
        assert!(!settle_one(&mut db, "scorePoint2", "cycle", 99).unwrap());
        assert!(!settle_one(&mut db, "scorePoint2", "cycle", 100).unwrap());
        assert_eq!(
            db.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        db.execute(
            "UPDATE players SET data=?1 WHERE id=2",
            [json!({"id":2,"userId":12,"isBan":false,"extra":{"mails":[]}}).to_string()],
        )
        .unwrap();
        assert!(settle_one(&mut db, "scorePoint2", "cycle", 100).unwrap());
        assert!(!settle_one(&mut db, "scorePoint2", "cycle", 100).unwrap());
        assert_eq!(
            db.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        for (id, expected) in [(1, 20), (2, 10)] {
            let raw: String = db
                .query_row("SELECT data FROM players WHERE id=?1", [id], |r| r.get(0))
                .unwrap();
            let p: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(p["extra"]["mails"][0]["dropList"][0]["count"], expected);
        }
    }
    #[test]
    fn notification_error_rolls_back_all() {
        let mut db = setup();
        insert(&db, 1, false, 0);
        db.execute("INSERT INTO recruit_periods VALUES('scorePoint2','cycle',100,?1,0)",[json!([{"rankBegin":1,"rankEnd":1,"limit":1,"rewards":[{"entityId":102,"count":1,"extra":{}}]}]).to_string()]).unwrap();
        db.execute(
            "INSERT INTO recruit_scores VALUES('scorePoint2','cycle',1,100)",
            [],
        )
        .unwrap();
        db.execute_batch("DROP TABLE notifications").unwrap();
        assert!(settle_one(&mut db, "scorePoint2", "cycle", 100).is_err());
        let raw: String = db
            .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
            .unwrap();
        let p: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(p["extra"]["mails"], json!([]));
        assert_eq!(
            db.query_row("SELECT settled FROM recruit_periods", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    #[test]
    fn simultaneous_workers_cannot_award_twice() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settlement.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT);CREATE TABLE recruit_periods(name TEXT,period TEXT,end INTEGER,ranking TEXT,settled INTEGER DEFAULT 0,PRIMARY KEY(name,period));CREATE TABLE recruit_scores(name TEXT,period TEXT,player INTEGER,score INTEGER,PRIMARY KEY(name,period,player));CREATE TABLE notifications(account INTEGER,event TEXT,data TEXT);CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT);").unwrap();
        insert(&db, 1, false, 0);
        db.execute("INSERT INTO recruit_periods VALUES('scorePoint2','cycle',100,?1,0)", [json!([{"rankBegin":1,"rankEnd":1,"limit":1,"rewards":[{"entityId":102,"count":1,"extra":{}}]}]).to_string()]).unwrap();
        db.execute(
            "INSERT INTO recruit_scores VALUES('scorePoint2','cycle',1,100)",
            [],
        )
        .unwrap();
        drop(db);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let mut db = Connection::open(path).unwrap();
                    db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
                    barrier.wait();
                    settle_one(&mut db, "scorePoint2", "cycle", 100).unwrap()
                })
            })
            .collect();
        let wins = handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|v| *v)
            .count();
        assert_eq!(wins, 1);
        let db = Connection::open(path).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
}
