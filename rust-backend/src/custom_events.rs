//! Custom event panels and transactional claims using the production SQLite schema.
use crate::{activity_config, custom_event_rules as rules, rewards::Rewards, storage::WriteError};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Value};

fn label(metric: &str) -> Result<&'static str, WriteError> {
    Ok(match metric {
        "none" => "Quà theo lịch",
        "gem_spent" => "Tiêu Gem",
        "adventure_wins" => "Vượt màn thắng (gồm quét màn)",
        "summon_draws" => "Quay thường / cao cấp",
        "endless_floor" => "Tầng Xà Đạo cao nhất đã vượt",
        "combat_power" => "Tổng lực chiến hiện tại",
        "player_level" => "Cấp nhân vật hiện tại",
        "vip_level" => "Cấp VIP hiện tại",
        "expedition_floor" => "Cửa Viễn Chinh cao nhất từng nhận",
        "six_expedition_floor" => "Cửa Viễn Chinh Lục Đạo cao nhất từng nhận",
        "voucher_spent" => "Vé nạp đã dùng mua gói",
        _ => return Err(WriteError::Rejected),
    })
}
fn requirement(item: &Value) -> Result<(&str, i64), WriteError> {
    let r = &item["requirement"];
    if r.is_null() {
        return Ok(("none", 0));
    }
    let metric = r["metric"].as_str().ok_or(WriteError::Rejected)?;
    label(metric)?;
    let target = if metric == "none" {
        0
    } else {
        r["target"]
            .as_i64()
            .filter(|x| (1..=1_000_000_000_000).contains(x))
            .ok_or(WriteError::Rejected)?
    };
    Ok((metric, target))
}
fn loot(item: &Value, index: usize) -> Result<Value, WriteError> {
    if index > 0 {
        return item["extraTiers"]
            .as_array()
            .and_then(|v| v.get(index - 1))
            .and_then(|t| t.get("rewards"))
            .filter(|v| v.is_array())
            .cloned()
            .ok_or(WriteError::Rejected);
    }
    if let Some(rows) = item["rewards"].as_array().filter(|v| !v.is_empty()) {
        return Ok(json!(rows));
    }
    let gem = item["gem"].as_i64().unwrap_or(0);
    Ok(if gem > 0 {
        json!([{"entityId":102,"count":gem,"extra":{}}])
    } else {
        json!([])
    })
}
fn claimed(
    tx: &Transaction<'_>,
    id: &str,
    player: i64,
    period: &str,
    index: usize,
) -> Result<bool, WriteError> {
    let row: Option<i64> = if index > 0 {
        tx.query_row(
            "SELECT 1 FROM event_tier_claims WHERE event=?1 AND player=?2 AND period=?3 AND idx=?4",
            params![id, player, period, index as i64],
            |r| r.get(0),
        )
        .optional()?
    } else if period == "once" {
        tx.query_row(
            "SELECT 1 FROM event_claims WHERE event=?1 AND player=?2",
            params![id, player],
            |r| r.get(0),
        )
        .optional()?
    } else {
        tx.query_row(
            "SELECT 1 FROM event_window_claims WHERE event=?1 AND player=?2 AND period=?3",
            params![id, player, period],
            |r| r.get(0),
        )
        .optional()?
    };
    Ok(row.is_some())
}
fn tier_target(item: &Value, index: usize, default: i64) -> Result<i64, WriteError> {
    if index == 0 {
        Ok(default)
    } else {
        item["extraTiers"]
            .as_array()
            .and_then(|v| v.get(index - 1))
            .and_then(|v| v["target"].as_i64())
            .filter(|v| *v >= 0)
            .ok_or(WriteError::Rejected)
    }
}
fn load(tx: &Transaction<'_>, name: &str) -> Result<Option<Value>, WriteError> {
    let raw: Option<String> = tx
        .query_row("SELECT data FROM events WHERE id=?1", [name], |r| r.get(0))
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
}

pub fn refresh(tx: &Transaction<'_>, player: &mut Value, now_ms: i64) -> Result<(), WriteError> {
    let mut stmt = tx.prepare("SELECT id,data FROM events ORDER BY rowid")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    let level = player["level"].as_i64().ok_or(WriteError::Rejected)?;
    let old = player["privateManagedEventIds"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let map = player["activity"]["map"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    for name in old {
        if let Some(name) = name.as_str() {
            map.remove(name);
        }
    }
    let mut ids = Vec::new();
    for (key, raw) in rows {
        let item: Value = serde_json::from_str(&raw)?;
        if item["deleted"] == true {
            continue;
        }
        if item["id"].as_str() != Some(&key) {
            return Err(WriteError::Rejected);
        }
        let w = rules::window(&item, now_ms.div_euclid(1000)).map_err(|_| WriteError::Rejected)?;
        let (metric, target) = requirement(&item)?;
        let progress = rules::progress(tx, player, &item, now_ms.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        let min = item
            .get("minLevel")
            .map_or(Some(1), Value::as_i64)
            .ok_or(WriteError::Rejected)?;
        let title = item["name"].as_str().unwrap_or(&key);
        let mut tiers = Vec::new();
        let total = 1 + item["extraTiers"].as_array().map_or(0, Vec::len);
        for i in 0..total {
            let needed = tier_target(&item, i, target)?;
            let text = if metric == "none" {
                title.to_owned()
            } else {
                format!("{}: {} / {}", label(metric)?, progress, needed)
            };
            let status = if claimed(tx, &key, id, &w.period, i)? {
                3
            } else if w.active && level >= min && progress >= needed {
                2
            } else {
                1
            };
            tiers.push(json!({"dropListDesc":activity_config::description(&loot(&item,i)?).map_err(|_|WriteError::Rejected)?,"needMap":{"playerLevel":min},"status":status,"desc":text,"desci18n":text}));
        }
        let enabled = item.get("enabled").and_then(Value::as_bool).unwrap_or(true);
        let mut panel = json!({"name":key,"title":title,"type":"login","desc":item["description"].as_str().filter(|v|!v.is_empty()).unwrap_or(title),"resId":126,"priority":item.get("priority").and_then(Value::as_i64).unwrap_or(200),"start_time":if enabled {w.start.checked_mul(1000).ok_or(WriteError::Rejected)?}else{0},"end_time":if enabled {w.end.checked_mul(1000).ok_or(WriteError::Rejected)?}else{1},"reachMap":{"playerLevel":level},"rewards":tiers});
        if item["presentation"] == "topup" {
            panel["resId"] = json!(109);
            panel["leftResId"] = json!(2);
            panel["itemResId"] = json!(3);
        }
        player["activity"]["map"][&key] = panel;
        ids.push(json!(key));
    }
    player["privateManagedEventIds"] = json!(ids);
    Ok(())
}

pub fn claim(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    name: &str,
    index: usize,
    now_ms: i64,
) -> Result<Value, WriteError> {
    let item = load(tx, name)?.ok_or(WriteError::Rejected)?;
    let w = rules::window(&item, now_ms.div_euclid(1000)).map_err(|_| WriteError::Rejected)?;
    let level = player["level"].as_i64().ok_or(WriteError::Rejected)?;
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    let (_, target) = requirement(&item)?;
    let needed = tier_target(&item, index, target)?;
    if !w.active
        || level
            < item
                .get("minLevel")
                .map_or(Some(1), Value::as_i64)
                .ok_or(WriteError::Rejected)?
        || rules::progress(tx, player, &item, now_ms.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?
            < needed
    {
        return Err(WriteError::Rejected);
    }
    if index > 0 {
        tx.execute(
            "INSERT INTO event_tier_claims(event,player,period,idx) VALUES(?1,?2,?3,?4)",
            params![name, id, w.period, index as i64],
        )?;
    } else if w.period == "once" {
        tx.execute(
            "INSERT INTO event_claims(event,player) VALUES(?1,?2)",
            params![name, id],
        )?;
    } else {
        tx.execute(
            "INSERT INTO event_window_claims(event,player,period) VALUES(?1,?2,?3)",
            params![name, id, w.period],
        )?;
    }
    rewards
        .grant(
            player,
            loot(&item, index)?.as_array().ok_or(WriteError::Rejected)?,
            now_ms,
        )
        .map_err(|_| WriteError::Rejected)
}
