//! Rebuild game-native activity icon and lobby visibility metadata.
use crate::{activity_config, custom_event_rules, storage::WriteError};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

const TEMPLATES: &[&str] = &[
    "signIn",
    "saveGemUpgradeLevel",
    "saveGemUpgradeLevelFree",
    "task_active",
    "privateLogin",
    "buyCard7day",
    "upgradeVip",
    "privateSelect",
    "endless_reward",
    "dreamRollQuest",
    "privateSpWish",
    "scorePoint1",
    "scorePoint2",
    "scorePoint3",
    "scorePointStarSign",
    "dream",
    "dial:luck",
    "dial:vip",
    "dial:svip",
    "dial:shen",
    "dial:pay",
];
fn config(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
fn show(item: &Value) -> bool {
    item.get("showIcon")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}
fn order(item: &Value) -> Result<i64, WriteError> {
    item.get("iconOrder")
        .map_or(Some(100), Value::as_i64)
        .and_then(|x| x.checked_add(1))
        .ok_or(WriteError::Rejected)
}
fn image<'a>(item: &'a Value, default: &'a str) -> &'a str {
    item.get("iconImage")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
}

pub fn refresh(tx: &Transaction<'_>, player: &mut Value, now_ms: i64) -> Result<(), WriteError> {
    let level = player["level"].as_i64().ok_or(WriteError::Rejected)?;
    let mut icons = Map::new();
    let mut orders = Map::new();
    let mut images = Map::new();
    let mut lobby = Map::new();
    for name in TEMPLATES {
        let cfg = config(tx, name)?;
        let open = activity_config::is_open(&cfg, now_ms).map_err(|_| WriteError::Rejected)?;
        icons.insert(
            (*name).into(),
            json!(if open && show(&cfg) { 1 } else { 2 }),
        );
        orders.insert((*name).into(), json!(order(&cfg)?));
        images.insert((*name).into(), json!(image(&cfg, "none")));
    }
    let pack = config(tx, "privatePackIcon")?;
    icons.insert(
        "packActivity".into(),
        json!(if show(&pack) { 1 } else { 2 }),
    );
    orders.insert("packActivity".into(), json!(order(&pack)?));
    images.insert("packActivity".into(), json!(image(&pack, "none")));
    let mut stmt = tx.prepare("SELECT id,data FROM events ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (name, raw) = row?;
        let item: Value = serde_json::from_str(&raw)?;
        if item["id"].as_str() != Some(&name) {
            return Err(WriteError::Rejected);
        }
        let active = custom_event_rules::window(&item, now_ms.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?
            .active;
        let visible = active && show(&item);
        let icon_order = order(&item)?;
        icons.insert(name.clone(), json!(if visible { 1 } else { 2 }));
        orders.insert(name.clone(), json!(icon_order));
        images.insert(name.clone(), json!(image(&item, "none")));
        let minimum = item
            .get("minLevel")
            .map_or(Some(1), Value::as_i64)
            .ok_or(WriteError::Rejected)?;
        if visible
            && level >= minimum
            && item
                .get("showLobby")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            lobby.insert(name.clone(),json!({"name":item["name"].as_str().unwrap_or(&name),"image":image(&item,"126"),"order":icon_order}));
        }
    }
    let activity = player["activity"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    activity.insert("privateIcon".into(), Value::Object(icons));
    activity.insert("privateIconOrder".into(), Value::Object(orders));
    activity.insert("privateIconImage".into(), Value::Object(images));
    activity.insert("privateLobbyEvents".into(), Value::Object(lobby));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    #[test]
    fn icons_follow_config_schedule_level_and_removal() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT); CREATE TABLE events(id TEXT PRIMARY KEY,data TEXT);").unwrap();
        let cfg = json!({"enabled":false,"showIcon":true,"iconOrder":8,"iconImage":"105"});
        db.execute(
            "INSERT INTO ops_records VALUES('activity:signIn',?1)",
            [cfg.to_string()],
        )
        .unwrap();
        let mut event = json!({"id":"custom","name":"Event","start":100,"end":200,"showIcon":true,"showLobby":true,"minLevel":10,"iconOrder":7,"iconImage":"132"});
        db.execute(
            "INSERT INTO events VALUES('custom',?1)",
            [event.to_string()],
        )
        .unwrap();
        let mut p = json!({"level":10,"activity":{}});
        let tx = db.transaction().unwrap();
        refresh(&tx, &mut p, 150_000).unwrap();
        assert_eq!(p["activity"]["privateIcon"]["signIn"], 2);
        assert_eq!(p["activity"]["privateIconOrder"]["signIn"], 9);
        assert_eq!(p["activity"]["privateIconImage"]["signIn"], "105");
        assert_eq!(
            p["activity"]["privateLobbyEvents"]["custom"],
            json!({"name":"Event","image":"132","order":8})
        );
        event["showIcon"] = json!(false);
        tx.execute(
            "UPDATE events SET data=?1 WHERE id='custom'",
            [event.to_string()],
        )
        .unwrap();
        refresh(&tx, &mut p, 150_000).unwrap();
        assert_eq!(p["activity"]["privateIcon"]["custom"], 2);
        assert!(p["activity"]["privateLobbyEvents"].get("custom").is_none());
        event["showIcon"] = json!(true);
        event["minLevel"] = json!(11);
        event["iconImage"] = json!("");
        tx.execute(
            "UPDATE events SET data=?1 WHERE id='custom'",
            [event.to_string()],
        )
        .unwrap();
        refresh(&tx, &mut p, 150_000).unwrap();
        assert_eq!(p["activity"]["privateIcon"]["custom"], 1);
        assert_eq!(p["activity"]["privateIconImage"]["custom"], "none");
        assert!(p["activity"]["privateLobbyEvents"].get("custom").is_none());
        refresh(&tx, &mut p, 200_000).unwrap();
        assert_eq!(p["activity"]["privateIcon"]["custom"], 2);
    }
}
