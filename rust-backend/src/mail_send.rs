//! Transactional player-to-player mail and durable notification enqueue.
use crate::storage::WriteError;
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

pub fn send(
    tx: &Transaction<'_>,
    sender: &Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<(), WriteError> {
    let sender_id = sender["id"].as_i64().ok_or(WriteError::Rejected)?;
    let target = args
        .get("targetId")
        .and_then(Value::as_i64)
        .filter(|v| (1..=1_000_000_000).contains(v) && *v != sender_id)
        .ok_or(WriteError::Rejected)?;
    let body = args
        .get("content")
        .and_then(Value::as_str)
        .filter(|s| {
            !s.trim().is_empty()
                && s.chars().count() <= 500
                && !s
                    .chars()
                    .any(|c| (c < ' ' && c != '\n') || c == '<' || c == '>')
        })
        .ok_or(WriteError::Rejected)?;
    let name = sender["name"].as_str().ok_or(WriteError::Rejected)?;
    let raw: Option<String> = tx
        .query_row("SELECT data FROM players WHERE id=?1", [target], |r| {
            r.get(0)
        })
        .optional()?;
    let mut other: Value = serde_json::from_str(&raw.ok_or(WriteError::Rejected)?)?;
    let account = other["userId"].as_i64().ok_or(WriteError::Rejected)?;
    let mails = other["extra"]["mails"]
        .as_array_mut()
        .ok_or(WriteError::Rejected)?;
    if mails.len() >= 200 {
        return Err(WriteError::Rejected);
    }
    let mut stmt =
        tx.prepare("SELECT detail FROM audit WHERE action='send_mail' AND created>?1")?;
    let details = stmt.query_map([now / 1000 - 60], |r| r.get::<_, String>(0))?;
    let mut recent = 0;
    for detail in details {
        let detail: Value = serde_json::from_str(&detail?)?;
        if detail["player"].as_i64() == Some(sender_id) {
            recent += 1;
        }
    }
    if recent >= 10 {
        return Err(WriteError::Rejected);
    }
    let mut bytes = [0u8; 12];
    OsRng.fill_bytes(&mut bytes);
    let mail = json!({"_id":hex::encode(bytes),"senderId":sender_id,"senderName":name,"title":name,"body":body.trim(),"status":1,"isSys":false,"dropList":[],"ctime":now});
    mails.push(mail.clone());
    if tx.execute(
        "UPDATE players SET data=?1 WHERE id=?2",
        params![serde_json::to_string(&other)?, target],
    )? != 1
    {
        return Err(WriteError::Rejected);
    }
    tx.execute(
        "INSERT INTO notifications(account,event,data) VALUES(?1,'onNewMail',?2)",
        params![account, json!({"mail":mail}).to_string()],
    )?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'send_mail',?2)",
        params![
            now / 1000,
            json!({"player":sender_id,"target":target}).to_string()
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn notification_failure_rolls_back_recipient_mail() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT NOT NULL); CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT)").unwrap();
        db.execute(
            "INSERT INTO players VALUES(2,?1)",
            [json!({"id":2,"userId":7,"extra":{"mails":[]}}).to_string()],
        )
        .unwrap();
        let tx = db.transaction().unwrap();
        assert!(send(
            &tx,
            &json!({"id":1,"name":"Goku"}),
            json!({"targetId":2,"content":"hi"}).as_object().unwrap(),
            1_800_000_000_000
        )
        .is_err());
        tx.rollback().unwrap();
        let raw: String = db
            .query_row("SELECT data FROM players WHERE id=2", [], |r| r.get(0))
            .unwrap();
        let player: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(player["extra"]["mails"], json!([]));
    }
    #[test]
    fn mail_limit_and_notification_share_transaction() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT NOT NULL); CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT); CREATE TABLE notifications(account INTEGER,event TEXT,data TEXT)").unwrap();
        db.execute(
            "INSERT INTO players VALUES(2,?1)",
            [json!({"id":2,"userId":7,"extra":{"mails":[]}}).to_string()],
        )
        .unwrap();
        let sender = json!({"id":1,"name":"Goku"});
        let args = json!({"targetId":2,"content":" chào "})
            .as_object()
            .unwrap()
            .clone();
        for _ in 0..10 {
            let tx = db.transaction().unwrap();
            send(&tx, &sender, &args, 1_800_000_000_000).unwrap();
            tx.commit().unwrap();
        }
        let tx = db.transaction().unwrap();
        assert!(send(&tx, &sender, &args, 1_800_000_000_000).is_err());
        tx.rollback().unwrap();
        let count: i64 = db
            .query_row("SELECT count(*) FROM notifications", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 10);
        let raw: String = db
            .query_row("SELECT data FROM players WHERE id=2", [], |r| r.get(0))
            .unwrap();
        let player: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(player["extra"]["mails"].as_array().unwrap().len(), 10);
        assert_eq!(player["extra"]["mails"][0]["body"], "chào");
    }
}
