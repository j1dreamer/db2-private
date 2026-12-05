//! Use box, consumable and cosmetic items on a copy; errors leave the player unchanged.
use crate::{boxes, drops::DropTables, rewards::Rewards};
use rand::Rng;
use serde_json::{json, Value};
#[derive(Debug)]
pub enum UseError {
    InvalidItem,
    InvalidAmount,
    InvalidEffect,
    Duplicate,
    Data,
}
pub fn use_with(
    rewards: &Rewards,
    drops: &DropTables,
    player: &mut Value,
    index: i64,
    count: i64,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, UseError> {
    if index < 0 {
        return Err(UseError::InvalidItem);
    }
    let item = player
        .pointer("/bag/items")
        .and_then(|v| v.get(index.to_string()))
        .ok_or(UseError::InvalidItem)?
        .clone();
    let expires = item["expireTime"].as_i64().unwrap_or(0);
    if expires != 0 && expires < now {
        return Err(UseError::InvalidItem);
    }
    if count < 1 || count > 1000 || item["count"].as_i64().is_none_or(|n| count > n) {
        return Err(UseError::InvalidAmount);
    }
    let item_idx = item["idx"].as_i64().ok_or(UseError::Data)?;
    let kind = item["kindId"].as_i64().ok_or(UseError::Data)?;
    let row = rewards
        .entities
        .get(kind)
        .map_err(|_| UseError::InvalidItem)?;
    let typ = row["type"].as_str().ok_or(UseError::Data)?;
    if typ == "box" {
        return boxes::open_with(rewards, player, index, count, now, below)
            .map_err(|_| UseError::InvalidEffect);
    }
    let cfg = &row["extra"];
    let mut p = player.clone();
    let mut result = json!({});
    if typ == "consumables" {
        if cfg["roleExp"].as_i64().unwrap_or(0) != 0 {
            return Err(UseError::InvalidEffect);
        }
        if let Some(class) = cfg["dropClassId"].as_i64().filter(|v| *v != 0) {
            let cost = cfg["costCount"].as_i64().unwrap_or(1);
            if cost <= 0 || count % cost != 0 {
                return Err(UseError::InvalidAmount);
            }
            let mut items = Vec::new();
            for _ in 0..count / cost {
                items.extend(drops.draw_with(class, below).map_err(|_| UseError::Data)?);
            }
            take(&mut p, item_idx, count)?;
            result = rewards
                .grant(&mut p, &items, now)
                .map_err(|_| UseError::Data)?;
        } else if let Some(value) = cfg["actionPoint"].as_i64().filter(|v| *v != 0) {
            add(
                &mut p,
                "actionPoint",
                value.checked_mul(count).ok_or(UseError::Data)?,
            )?;
            take(&mut p, item_idx, count)?;
        } else if let Some(value) = cfg["skillPoint"].as_i64().filter(|v| *v != 0) {
            add(
                &mut p,
                "skillPoint",
                value.checked_mul(count).ok_or(UseError::Data)?,
            )?;
            take(&mut p, item_idx, count)?;
        } else if let Some(money) = cfg["money"].as_object() {
            let mut items = Vec::new();
            for (k, v) in money {
                let kind = k.parse::<i64>().map_err(|_| UseError::Data)?;
                let amount = v
                    .as_i64()
                    .and_then(|n| n.checked_mul(count))
                    .ok_or(UseError::Data)?;
                items.push(json!({"entityId":kind,"count":amount,"extra":{}}));
            }
            take(&mut p, item_idx, count)?;
            result = rewards
                .grant(&mut p, &items, now)
                .map_err(|_| UseError::Data)?;
        } else {
            return Err(UseError::InvalidEffect);
        }
    } else if ["title", "frame", "chatSkin"].contains(&typ) {
        if count != 1 {
            return Err(UseError::InvalidAmount);
        }
        let image = cfg["imgId"].as_i64().ok_or(UseError::Data)?;
        if typ == "title" {
            let titles = p
                .get_mut("titleInfoMap")
                .and_then(Value::as_object_mut)
                .ok_or(UseError::Data)?;
            let key = image.to_string();
            let old = titles.get(&key).and_then(|v| v["expireTime"].as_i64());
            if old == Some(0) {
                return Err(UseError::Duplicate);
            }
            let hours = cfg["keepHours"].as_i64().unwrap_or(-1);
            let expiry = if hours < 0 {
                0
            } else {
                now.max(old.unwrap_or(0))
                    .checked_add(hours.checked_mul(3_600_000).ok_or(UseError::Data)?)
                    .ok_or(UseError::Data)?
            };
            titles.insert(key, json!({"imgId":image,"expireTime":expiry}));
        } else {
            let key = if typ == "frame" {
                "frameIds"
            } else {
                "chatSkinIds"
            };
            let list = p
                .get_mut(key)
                .and_then(Value::as_array_mut)
                .ok_or(UseError::Data)?;
            if list.iter().any(|v| v.as_i64() == Some(image)) {
                return Err(UseError::Duplicate);
            }
            list.push(json!(image));
        }
        take(&mut p, item_idx, count)?;
    } else {
        return Err(UseError::InvalidEffect);
    }
    *player = p;
    Ok(result)
}
pub fn use_item(
    rewards: &Rewards,
    drops: &DropTables,
    player: &mut Value,
    index: i64,
    count: i64,
    now: i64,
) -> Result<Value, UseError> {
    let mut rng = rand::rngs::OsRng;
    use_with(rewards, drops, player, index, count, now, &mut |n| {
        rng.gen_range(0..n)
    })
}
fn take(p: &mut Value, index: i64, count: i64) -> Result<(), UseError> {
    let items = p
        .pointer_mut("/bag/items")
        .and_then(Value::as_object_mut)
        .ok_or(UseError::Data)?;
    let key = index.to_string();
    let item = items.get_mut(&key).ok_or(UseError::InvalidItem)?;
    let left = item["count"].as_i64().ok_or(UseError::Data)? - count;
    if left < 0 {
        return Err(UseError::InvalidAmount);
    }
    if left == 0 {
        items.shift_remove(&key);
    } else {
        item["count"] = json!(left)
    }
    Ok(())
}
fn add(p: &mut Value, key: &str, amount: i64) -> Result<(), UseError> {
    let n = p[key]
        .as_i64()
        .and_then(|v| v.checked_add(amount))
        .ok_or(UseError::Data)?;
    p[key] = json!(n);
    Ok(())
}
