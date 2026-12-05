//! Weighted standard-shop refreshes using the existing SQLite economy edits.
use crate::{inventory, rewards::Rewards, storage::WriteError};
use chrono::{Duration, TimeZone, Timelike, Utc};
use rand::Rng;
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

fn integer(value: Option<&Value>, default: i64) -> i64 {
    value.and_then(Value::as_i64).unwrap_or(default)
}

fn settings(tx: &Transaction<'_>, kind: i64, rewards: &Rewards) -> Result<Value, WriteError> {
    let key = format!("economy:shop:{kind}");
    let data: Option<String> = tx
        .query_row("SELECT data FROM ops_records WHERE key=?1", [&key], |r| {
            r.get(0)
        })
        .optional()?;
    if let Some(data) = data {
        return serde_json::from_str(&data).map_err(WriteError::from);
    }
    let hours = rewards.entities.constants()["server"]["SHOP"]["CONSTS"]["REFRESH_HOURS_MAP"]
        [kind.to_string()]
    .clone();
    Ok(json!({"hours":hours,"rows":{}}))
}

fn shop_rows(kind: i64, config: &Value, rewards: &Rewards) -> Vec<Value> {
    rewards
        .shop_rows
        .iter()
        .filter(|row| row["type"].as_i64() == Some(kind))
        .filter_map(|base| {
            let mut row = base.clone();
            if kind == 13 && row["requireEntityId"].as_i64() == Some(84) {
                row["requireEntityId"] = rewards.entities.constants()["server"]["CONSTS"]
                    ["ENTITY_ID"]["TOP_ARENA_3V3_COIN"]
                    .clone();
            }
            if let Some(edit) = config["rows"][row["kindId"].to_string()].as_object() {
                for (key, value) in edit {
                    row[key] = value.clone();
                }
            }
            if row["enabled"].as_bool().unwrap_or(true) {
                Some(row)
            } else {
                None
            }
        })
        .collect()
}

fn stock(player: &Value, kind: i64, rows: &[Value]) -> Result<Value, WriteError> {
    let level = player["level"].as_i64().ok_or(WriteError::InvalidProfile)?;
    let mut groups: std::collections::BTreeMap<String, Vec<&Value>> =
        std::collections::BTreeMap::new();
    for row in rows {
        if row["minLevel"].as_i64().unwrap_or(i64::MIN) <= level
            && row["maxLevel"].as_i64().unwrap_or(i64::MAX) >= level
        {
            let group = row["group"]
                .as_i64()
                .ok_or(WriteError::InvalidProfile)?
                .to_string();
            groups.entry(group).or_default().push(row);
        }
    }
    let mut rng = rand::thread_rng();
    let mut out = Map::new();
    for candidates in groups.values() {
        let total: u64 = candidates
            .iter()
            .map(|r| r["weight"].as_u64().unwrap_or(0))
            .sum();
        let row = if candidates.len() == 1 {
            candidates[0]
        } else if total > 0 {
            let mut roll = rng.gen_range(0..total);
            let mut chosen = candidates[0];
            for candidate in candidates {
                let weight = candidate["weight"].as_u64().unwrap_or(0);
                if roll < weight {
                    chosen = candidate;
                    break;
                }
                roll -= weight;
            }
            chosen
        } else {
            candidates[rng.gen_range(0..candidates.len())]
        };
        let low = row["minCount"].as_i64().ok_or(WriteError::InvalidProfile)?;
        let high = row["maxCount"].as_i64().unwrap_or(low).max(low);
        if low < 1 {
            return Err(WriteError::InvalidProfile);
        }
        let amount = rng.gen_range(low..=high);
        let id = row["kindId"].as_i64().ok_or(WriteError::InvalidProfile)?;
        out.insert(id.to_string(), json!({"entityId":row["entityId"],"moneyId":row["requireEntityId"],
            "count":amount,"price":row["price"].as_i64().ok_or(WriteError::InvalidProfile)?.checked_mul(amount).ok_or(WriteError::NumericOverflow)?,
            "isSaleOut":false,"requireVip":row["requireVip"],"shopType":kind,"priority":row["priority"],
            "isUnlimit":row["isUnlimit"].as_bool().unwrap_or(false),"privateGroup":row["group"]}));
    }
    Ok(Value::Object(out))
}

/// Initialize and rotate persisted shop stock on player entry. Sales remain
/// consumed across an admin edit when the current time slot has not changed.
pub fn refresh_due(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    now: i64,
) -> Result<bool, WriteError> {
    let mut changed = false;
    if player
        .get("privateShopStockVersion")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        == 0
    {
        let mut goods = Map::new();
        let mut slots = Map::new();
        let mut refresh_times = Map::new();
        for kind in 1..=14 {
            let config = settings(tx, kind, rewards)?;
            let rows = shop_rows(kind, &config, rewards);
            goods.insert(kind.to_string(), stock(player, kind, &rows)?);
            slots.insert(kind.to_string(), json!(slot(kind, &config, now)?));
            refresh_times.insert(kind.to_string(), json!(0));
        }
        player["shop"]["goodsMap"] = Value::Object(goods);
        player["shop"]["refreshTimesMap"] = Value::Object(refresh_times);
        player["privateShopSlots"] = Value::Object(slots);
        player["privateShopStockVersion"] = json!(1);
        player["privateShopConfigStamps"] = json!({});
        changed = true;
    }
    for kind in 1..=14 {
        let key = kind.to_string();
        let config = settings(tx, kind, rewards)?;
        let next_slot = slot(kind, &config, now)?;
        let prior_slot = player["privateShopSlots"][&key]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let version: i64 = tx
            .query_row(
                "SELECT version FROM ops_records WHERE key=?1",
                [format!("economy:shop:{kind}")],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let stamp = version.to_string();
        if prior_slot == next_slot
            && player["privateShopConfigStamps"][&key].as_str() == Some(&stamp)
        {
            continue;
        }
        let same_slot = prior_slot == next_slot;
        let rows = shop_rows(kind, &config, rewards);
        let mut source_groups = std::collections::HashMap::new();
        for row in &rows {
            if let (Some(id), Some(group)) = (row["kindId"].as_i64(), row.get("group")) {
                source_groups.insert(id.to_string(), group.clone());
            }
        }
        let prior = player["shop"]["goodsMap"][&key]
            .as_object()
            .cloned()
            .unwrap_or_default();
        let mut bought = std::collections::HashSet::new();
        if same_slot {
            for (id, item) in &prior {
                if item["isSaleOut"].as_bool().unwrap_or(false) {
                    let group = item
                        .get("privateGroup")
                        .cloned()
                        .or_else(|| source_groups.get(id).cloned());
                    if let Some(group) = group {
                        bought.insert(group.to_string());
                    }
                }
            }
        }
        let mut fresh = stock(player, kind, &rows)?;
        if let Some(items) = fresh.as_object_mut() {
            for (id, item) in items {
                let was_sold = prior
                    .get(id)
                    .is_some_and(|old| old["isSaleOut"].as_bool().unwrap_or(false));
                let group_sold = item
                    .get("privateGroup")
                    .is_some_and(|g| bought.contains(&g.to_string()));
                if same_slot && (was_sold || group_sold) {
                    item["isSaleOut"] = json!(true);
                }
            }
        }
        player["shop"]["goodsMap"][&key] = fresh;
        player["privateShopSlots"][&key] = json!(next_slot);
        player["privateShopConfigStamps"][&key] = json!(stamp);
        changed = true;
    }
    Ok(changed)
}

fn slot(kind: i64, config: &Value, now: i64) -> Result<String, WriteError> {
    let hours = config["hours"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or(WriteError::Rejected)?;
    let mut parsed = Vec::new();
    for value in hours {
        let hour = value
            .as_i64()
            .filter(|n| (0..=23).contains(n))
            .ok_or(WriteError::Rejected)?;
        parsed.push(hour);
    }
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(WriteError::Rejected)?;
    let available: Vec<i64> = parsed
        .iter()
        .copied()
        .filter(|h| *h <= local.hour() as i64)
        .collect();
    let chosen = available
        .iter()
        .copied()
        .max()
        .unwrap_or_else(|| *parsed.iter().max().unwrap());
    let day = if available.is_empty() {
        local.date_naive().pred_opt().ok_or(WriteError::Rejected)?
    } else {
        local.date_naive()
    };
    let _ = kind;
    Ok(format!("{}_{}", day, chosen))
}

pub fn refresh(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let kind = args
        .get("type")
        .and_then(Value::as_i64)
        .filter(|n| (1..=14).contains(n))
        .ok_or(WriteError::Rejected)?;
    let level = player["level"].as_i64().unwrap_or(0);
    let unlock = &rewards.entities.constants()["client"]["CONSTS"]["UNLOCK_LEVEL"];
    let required = match kind {
        9 => integer(unlock.get("WORSHIP_BATTLE"), 1),
        12 => integer(unlock.get("ISLAND"), 1),
        13 => integer(unlock.get("TOP_ARENA_3V3"), 1),
        14 => integer(unlock.get("STAR_SIGN"), 1),
        _ => integer(unlock.get("SHOP"), 1),
    };
    if level < required {
        return Err(WriteError::Rejected);
    }
    let config = settings(tx, kind, rewards)?;
    let key = kind.to_string();
    let default_costs = [json!(0), json!(50), json!(100), json!(100), json!(200)];
    let costs: &[Value] = rewards.entities.constants()["server"]["SHOP"]["CONSTS"]
        ["REFRESH_COST_MONEY_MAP"][&key]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&default_costs);
    if costs.is_empty() {
        return Err(WriteError::InvalidProfile);
    }
    let refresh_times = integer(player["shop"]["refreshTimesMap"].get(&key), 0).max(0) as usize;
    let index = (refresh_times + 1).min(costs.len() - 1);
    let cost = costs[index]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or(WriteError::InvalidProfile)?;
    let currency = rewards.entities.constants()["server"]["SHOP"]["CONSTS"]["REFRESH_MONEY_ID_MAP"]
        .get(&key)
        .and_then(Value::as_i64)
        .unwrap_or(102);
    inventory::consume(player, currency, cost, now).map_err(|_| WriteError::Rejected)?;
    let rows = shop_rows(kind, &config, rewards);
    player["shop"]["goodsMap"][&key] = stock(player, kind, &rows)?;
    player["shop"]["refreshTimesMap"][&key] = json!(refresh_times + 1);
    player["privateShopSlots"][&key] = json!(slot(kind, &config, now)?);
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'refresh_shop',?2)",
        params![
            now / 1000,
            json!({"player":player["id"],"type":kind}).to_string()
        ],
    )?;
    Ok(json!({"code":200,"_temp":{"route":"logic.shopHandler.refresh"}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn refresh_charges_gem_and_replaces_stock_atomically() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tables");
        let rewards = Rewards::load(&root).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER); CREATE TABLE audit(id INTEGER PRIMARY KEY,created INTEGER,action TEXT,detail TEXT);").unwrap();
        let tx = db.transaction().unwrap();
        let mut player = json!({"id":9,"level":100,"coin":0,"gem":1000,"costGem":0,"vip":{"level":0},
            "bag":{"lastIdx":1,"items":{}},"shop":{"goodsMap":{"1":{}},"refreshTimesMap":{"1":0}},"privateShopSlots":{}});
        let args = serde_json::from_value(json!({"type":1})).unwrap();
        refresh(&tx, &rewards, &mut player, &args, 1_700_000_000_000).unwrap();
        assert_eq!(player["gem"], 950);
        assert_eq!(player["costGem"], 50);
        assert_eq!(player["shop"]["refreshTimesMap"]["1"], 1);
        assert!(!player["shop"]["goodsMap"]["1"]
            .as_object()
            .unwrap()
            .is_empty());
        assert!(player["privateShopSlots"]["1"].as_str().is_some());
        tx.rollback().unwrap();
    }

    #[test]
    fn entry_rotation_initializes_stock_once_and_skips_an_unchanged_slot() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tables");
        let rewards = Rewards::load(&root).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER);",
        )
        .unwrap();
        let tx = db.transaction().unwrap();
        let mut player = json!({"id":9,"level":100,"vip":{"level":0},"shop":{"goodsMap":{},"refreshTimesMap":{}}});
        assert!(refresh_due(&tx, &rewards, &mut player, 1_700_000_000_000).unwrap());
        assert!(!player["shop"]["goodsMap"]["1"]
            .as_object()
            .unwrap()
            .is_empty());
        assert!(!refresh_due(&tx, &rewards, &mut player, 1_700_000_000_100).unwrap());
        tx.rollback().unwrap();
    }
}
