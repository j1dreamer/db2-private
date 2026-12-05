//! Idempotent SP banner ranking settlement against the existing player schema.
use crate::storage::WriteError;
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};

pub fn settle_banner(db: &mut Connection, id: &str, now: i64) -> Result<bool, WriteError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let key = format!("sp-settled:{id}");
    if tx
        .query_row("SELECT 1 FROM ops_records WHERE key=?1", [&key], |r| {
            r.get::<_, i64>(0)
        })
        .optional()?
        .is_some()
    {
        return Ok(false);
    }
    let config: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key='sp-banners'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let config: Value = config
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .unwrap_or_else(|| json!({"banners":[]}));
    let b = config["banners"]
        .as_array()
        .ok_or(WriteError::Rejected)?
        .iter()
        .find(|v| v["id"].as_str() == Some(id))
        .ok_or(WriteError::Rejected)?;
    if b["enabled"] != true || b["end"].as_i64().ok_or(WriteError::Rejected)? > now {
        return Ok(false);
    }
    let ranking = b["ranking"].as_array().ok_or(WriteError::Rejected)?;
    let mut stmt = tx.prepare("SELECT id,data FROM players")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut people = Vec::new();
    for (pid, raw) in rows {
        let player: Value = serde_json::from_str(&raw)?;
        if player["id"].as_i64() != Some(pid) {
            return Err(WriteError::Rejected);
        }
        let score = player["privateActivities"]["spCampaigns"][id]["times"]
            .as_i64()
            .unwrap_or(0);
        if score > 0 && player["isBan"] != true {
            people.push((pid, score, player));
        }
    }
    people.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let participants = people.len();
    let mut awards = Vec::new();
    for (i, (pid, score, player)) in people.into_iter().enumerate() {
        let rank = (i + 1) as i64;
        let mut loot = None;
        for rule in ranking {
            let first = rule["rankBegin"].as_i64().ok_or(WriteError::Rejected)?;
            let end = rule["rankEnd"].as_i64().ok_or(WriteError::Rejected)?;
            if first <= rank && rank <= end {
                loot = rule["rewards"].as_array().cloned();
                break;
            }
        }
        if let Some(items) = loot.filter(|v| !v.is_empty()) {
            if player["extra"]["mails"]
                .as_array()
                .ok_or(WriteError::Rejected)?
                .len()
                >= 200
            {
                return Ok(false);
            }
            awards.push((pid, score, rank, player, items));
        }
    }
    let count = awards.len();
    for (pid, score, rank, mut player, items) in awards {
        let account = player["userId"].as_i64().ok_or(WriteError::Rejected)?;
        let mut bytes = [0u8; 12];
        OsRng.fill_bytes(&mut bytes);
        let mail = json!({"_id":hex::encode(bytes),"senderId":0,"senderName":"Hệ thống","title":format!("{} · BXH #{rank}",b["name"].as_str().ok_or(WriteError::Rejected)?),"body":format!("Kết toán lượt ước: {score}. Luật thưởng riêng của server."),"status":1,"isSys":true,"dropList":items,"ctime":now.checked_mul(1000).ok_or(WriteError::Rejected)?});
        player["extra"]["mails"]
            .as_array_mut()
            .ok_or(WriteError::Rejected)?
            .push(mail.clone());
        if tx.execute(
            "UPDATE players SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&player)?, pid],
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
        "INSERT INTO ops_records(key,data,version,updated) VALUES(?1,?2,1,?3)",
        params![
            key,
            json!({"participants":participants,"mails":count,"settled":now}).to_string(),
            now
        ],
    )?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'sp_settlement',?2)",
        params![
            now,
            json!({"banner":id,"participants":participants,"mails":count}).to_string()
        ],
    )?;
    tx.commit()?;
    Ok(true)
}
pub fn settle_due(db: &mut Connection, now: i64) -> Result<usize, WriteError> {
    let raw: Option<String> = db
        .query_row(
            "SELECT data FROM ops_records WHERE key='sp-banners'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let config: Value = raw
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .unwrap_or_else(|| json!({"banners":[]}));
    let ids = config["banners"]
        .as_array()
        .ok_or(WriteError::Rejected)?
        .iter()
        .filter(|b| b["enabled"] == true && b["end"].as_i64().is_some_and(|v| v <= now))
        .map(|b| {
            b["id"]
                .as_str()
                .map(str::to_owned)
                .ok_or(WriteError::Rejected)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut count = 0;
    for id in ids {
        if settle_banner(db, &id, now)? {
            count += 1;
        }
    }
    Ok(count)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT);CREATE TABLE notifications(account INTEGER,event TEXT,data TEXT);CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT)").unwrap();
        let b = json!({"id":"x","name":"Banner","enabled":true,"end":100,"ranking":[{"rankBegin":1,"rankEnd":1,"rewards":[{"entityId":11,"count":3,"extra":{}}]},{"rankBegin":2,"rankEnd":2,"rewards":[{"entityId":11,"count":1,"extra":{}}]}]});
        c.execute(
            "INSERT INTO ops_records VALUES('sp-banners',?1,1,0)",
            [json!({"banners":[b]}).to_string()],
        )
        .unwrap();
        c
    }
    fn add(c: &Connection, id: i64, score: i64, banned: bool, full: bool) {
        let p = json!({"id":id,"userId":id+10,"isBan":banned,"extra":{"mails":vec![json!({});if full{200}else{0}]},"privateActivities":{"spCampaigns":{"x":{"times":score}}}});
        c.execute(
            "INSERT INTO players VALUES(?1,?2)",
            params![id, p.to_string()],
        )
        .unwrap();
    }
    #[test]
    fn full_mailbox_retries_and_only_settles_once() {
        let mut c = setup();
        add(&c, 1, 100, false, false);
        add(&c, 2, 100, false, true);
        add(&c, 3, 1000, true, false);
        assert!(!settle_banner(&mut c, "x", 99).unwrap());
        assert!(!settle_banner(&mut c, "x", 100).unwrap());
        assert_eq!(
            c.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        let mut p: Value = serde_json::from_str(
            &c.query_row("SELECT data FROM players WHERE id=2", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        )
        .unwrap();
        p["extra"]["mails"] = json!([]);
        c.execute("UPDATE players SET data=?1 WHERE id=2", [p.to_string()])
            .unwrap();
        assert!(settle_banner(&mut c, "x", 100).unwrap());
        assert!(!settle_banner(&mut c, "x", 100).unwrap());
        assert_eq!(
            c.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        for (id, amount) in [(1, 3), (2, 1)] {
            let raw: String = c
                .query_row("SELECT data FROM players WHERE id=?1", [id], |r| r.get(0))
                .unwrap();
            let p: Value = serde_json::from_str(&raw).unwrap();
            assert_eq!(p["extra"]["mails"][0]["dropList"][0]["count"], amount);
        }
    }
    #[test]
    fn notification_failure_rolls_back_marker_and_mail() {
        let mut c = setup();
        add(&c, 1, 100, false, false);
        c.execute_batch("DROP TABLE notifications").unwrap();
        assert!(settle_banner(&mut c, "x", 100).is_err());
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM ops_records WHERE key='sp-settled:x'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        let p: Value = serde_json::from_str(
            &c.query_row("SELECT data FROM players WHERE id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(p["extra"]["mails"], json!([]));
    }
    #[test]
    fn concurrent_workers_settle_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sp.sqlite");
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT);CREATE TABLE notifications(account INTEGER,event TEXT,data TEXT);CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT)").unwrap();
        let b = json!({"id":"x","name":"Banner","enabled":true,"end":100,"ranking":[{"rankBegin":1,"rankEnd":1,"rewards":[{"entityId":11,"count":3,"extra":{}}]}]});
        c.execute(
            "INSERT INTO ops_records VALUES('sp-banners',?1,1,0)",
            [json!({"banners":[b]}).to_string()],
        )
        .unwrap();
        add(&c, 1, 100, false, false);
        drop(c);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = (0..2)
            .map(|_| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let mut c = Connection::open(path).unwrap();
                    c.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
                    barrier.wait();
                    settle_banner(&mut c, "x", 100).unwrap()
                })
            })
            .collect();
        assert_eq!(
            workers
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(|v| *v)
                .count(),
            1
        );
        let c = Connection::open(path).unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM notifications", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
}
