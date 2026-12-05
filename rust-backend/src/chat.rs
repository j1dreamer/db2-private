//! Durable world, guild, and cross-server chat compatibility routes.
use crate::storage::WriteError;
use rusqlite::{params, Transaction};
use serde_json::{json, Map, Value};

fn channel_scope(player: &Value, kind: i64) -> Result<i64, WriteError> {
    match kind {
        1 => player["serverId"]
            .as_i64()
            .ok_or(WriteError::InvalidProfile),
        2 => player["guildId"].as_i64().ok_or(WriteError::Rejected),
        3 => Ok(0),
        _ => Err(WriteError::Rejected),
    }
}

fn history(tx: &Transaction<'_>, player: &Value, kind: i64) -> Result<Vec<Value>, WriteError> {
    let scope = if kind == 2 && player["guildId"].as_i64().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    } else {
        channel_scope(player, kind)?
    };
    let mut stmt = tx.prepare(
        "SELECT data FROM chat_messages WHERE kind=?1 AND scope=?2 ORDER BY id DESC LIMIT 100",
    )?;
    let rows = stmt.query_map(params![kind, scope], |row| row.get::<_, String>(0))?;
    let mut messages = rows
        .map(|raw| serde_json::from_str::<Value>(&raw?).map_err(WriteError::from))
        .collect::<Result<Vec<_>, _>>()?;
    messages.reverse();
    Ok(messages)
}

pub fn execute(
    tx: &Transaction<'_>,
    player: &mut Value,
    route: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    if route == "chat.chatHandler.getGuildLast" {
        let mut chat = Map::new();
        for (kind, key) in [(1, "worldList"), (2, "guildList"), (3, "allServerList")] {
            chat.insert(key.into(), Value::Array(history(tx, player, kind)?));
        }
        player["extra"]["chat"] = Value::Object(chat.clone());
        return Ok(json!({"code":200,"extra":{"chat":chat},"_temp":{"route":route}}));
    }
    if route != "logic.playerHandler.sendChat" {
        return Err(WriteError::Rejected);
    }
    let kind = args
        .get("type")
        .and_then(Value::as_i64)
        .filter(|v| (1..=3).contains(v))
        .ok_or(WriteError::Rejected)?;
    let words = args
        .get("words")
        .and_then(Value::as_str)
        .ok_or(WriteError::Rejected)?
        .trim();
    if words.is_empty()
        || words.encode_utf16().count() > 200
        || words
            .chars()
            .any(|c| c.is_control() || c == '<' || c == '>')
    {
        return Err(WriteError::Rejected);
    }
    if kind == 2 && player["guildId"].as_i64().unwrap_or(0) == 0 {
        return Err(WriteError::Rejected);
    }
    if kind == 3
        && player["vip"]["level"].as_i64().unwrap_or(0) < 6
        && player["level"].as_i64().unwrap_or(0) < 50
    {
        return Err(WriteError::Rejected);
    }
    let player_id = player["id"].as_i64().ok_or(WriteError::InvalidProfile)?;
    let recent: Option<i64> = tx
        .query_row(
            "SELECT created FROM chat_messages WHERE player=?1 ORDER BY id DESC LIMIT 1",
            [player_id],
            |row| row.get(0),
        )
        .optional()?;
    if recent.is_some_and(|created| now - created < 3000) {
        return Err(WriteError::Rejected);
    }
    let scope = channel_scope(player, kind)?;
    let message = json!({
        "type":kind,"words":words,"playerId":player_id,"playerName":player["name"],
        "playerLevel":player["level"],"playerPhotoInfo":player["photoInfo"],"ctime":now,
        "serverId":player["serverId"],"honourLevel":player.get("honourLevel").cloned().unwrap_or(json!(0))
    });
    tx.execute(
        "INSERT INTO chat_messages(player,kind,scope,created,data) VALUES(?1,?2,?3,?4,?5)",
        params![player_id, kind, scope, now, message.to_string()],
    )?;
    tx.execute(
        "DELETE FROM chat_messages WHERE kind=?1 AND scope=?2 AND id NOT IN (SELECT id FROM chat_messages WHERE kind=?1 AND scope=?2 ORDER BY id DESC LIMIT 100)",
        params![kind, scope],
    )?;
    let mut stmt = tx.prepare("SELECT account,data FROM players")?;
    let recipients = stmt.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    for recipient in recipients {
        let (account, raw) = recipient?;
        let other: Value = serde_json::from_str(&raw)?;
        let matches = kind == 3
            || (kind == 1 && other["serverId"].as_i64() == Some(scope))
            || (kind == 2 && other["guildId"].as_i64() == Some(scope));
        if matches {
            tx.execute(
                "INSERT INTO notifications(account,event,data) VALUES(?1,'onChat',?2)",
                params![account, message.to_string()],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'chat',?2)",
        params![now / 1000, json!({"player":player_id}).to_string()],
    )?;
    Ok(json!({"code":200,"_temp":{"route":route}}))
}

use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, TransactionBehavior};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn chat_send_persists_channel_history_and_durable_push() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-chat-{id}.sqlite"));
        let mut db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER,data TEXT); CREATE TABLE chat_messages(id INTEGER PRIMARY KEY AUTOINCREMENT,player INTEGER,kind INTEGER,scope INTEGER,created INTEGER,data TEXT); CREATE TABLE notifications(id INTEGER PRIMARY KEY AUTOINCREMENT,account INTEGER,event TEXT,data TEXT); CREATE TABLE audit(id INTEGER PRIMARY KEY AUTOINCREMENT,created INTEGER,action TEXT,detail TEXT);").unwrap();
        db.execute(
            "INSERT INTO players VALUES(2,20,?1)",
            [json!({"id":2,"serverId":1,"guildId":0}).to_string()],
        )
        .unwrap();
        let mut player = json!({"id":1,"serverId":1,"guildId":0,"name":"Goku","level":50,"vip":{"level":0},"photoInfo":{},"extra":{}});
        {
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .unwrap();
            let args = serde_json::from_value(json!({"type":1,"words":"Xin chào"})).unwrap();
            let response = execute(
                &tx,
                &mut player,
                "logic.playerHandler.sendChat",
                &args,
                10_000,
            )
            .unwrap();
            assert_eq!(response["code"], 200);
            tx.commit().unwrap();
        }
        assert_eq!(
            db.query_row("SELECT count(*) FROM chat_messages", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM notifications WHERE event='onChat'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        {
            let tx = db.transaction().unwrap();
            let args = Map::new();
            let response = execute(
                &tx,
                &mut player,
                "chat.chatHandler.getGuildLast",
                &args,
                10_500,
            )
            .unwrap();
            assert_eq!(
                response["extra"]["chat"]["worldList"][0]["words"],
                "Xin chào"
            );
        }
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
