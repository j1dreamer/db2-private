//! Atomic star upgrades and rate boosts for owned artifacts and fruits.
use crate::{inventory, inventory_grant::Entities};
use rand::Rng;
use serde_json::{json, Value};
#[derive(Debug)]
pub enum UpgradeError {
    InvalidItem,
    WrongType,
    MaxStar,
    MaxRate,
    Insufficient,
    InvalidData,
}
pub fn upgrade_with(
    entities: &Entities,
    player: &mut Value,
    index: i64,
    typ: &str,
    increase: bool,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, UpgradeError> {
    if !["artifact", "fruit"].contains(&typ) || index < 0 {
        return Err(UpgradeError::InvalidItem);
    }
    let item = player
        .pointer("/bag/items")
        .and_then(|v| v.get(index.to_string()))
        .ok_or(UpgradeError::InvalidItem)?;
    let expiry = item["expireTime"].as_i64().unwrap_or(0);
    if expiry != 0 && expiry < now {
        return Err(UpgradeError::InvalidItem);
    }
    let kind = item["kindId"].as_i64().ok_or(UpgradeError::InvalidData)?;
    let row = entities.get(kind).map_err(|_| UpgradeError::InvalidItem)?;
    if row["type"] != typ {
        return Err(UpgradeError::WrongType);
    }
    let cfg = entities
        .constants()
        .pointer(if typ == "artifact" {
            "/server/ARTIFACT/CONSTS"
        } else {
            "/server/FRUIT/CONSTS"
        })
        .ok_or(UpgradeError::InvalidData)?;
    let star = item["star"].as_i64().ok_or(UpgradeError::InvalidData)?;
    let times = item["increaseTimes"]
        .as_i64()
        .ok_or(UpgradeError::InvalidData)?;
    if star < 0 || times < 0 {
        return Err(UpgradeError::InvalidData);
    }
    if star >= cfg["MAX_STAR"].as_i64().ok_or(UpgradeError::InvalidData)? {
        return Err(UpgradeError::MaxStar);
    }
    let base = cfg["UPGRADE_SUCCESS_RATES"]
        .get((star + 1) as usize)
        .and_then(Value::as_f64)
        .ok_or(UpgradeError::InvalidData)?;
    let step = cfg["INCREASE_SUCCESS_RATE"]
        .as_f64()
        .ok_or(UpgradeError::InvalidData)?;
    let rate = base + step * (times as f64);
    let mut p = player.clone();
    let result = if increase {
        if times
            >= cfg["INCREASE_SUCCESS_RATE_MAX_TIMES"]
                .as_i64()
                .ok_or(UpgradeError::InvalidData)?
            || rate >= 1.0 - 1e-9
        {
            return Err(UpgradeError::MaxRate);
        }
        let cost = cfg["INCREASE_SUCCESS_RATE_COST_GEMS"]
            .get((times + 1) as usize)
            .and_then(Value::as_i64)
            .ok_or(UpgradeError::InvalidData)?;
        inventory::consume(&mut p, 102, cost, now).map_err(|_| UpgradeError::Insufficient)?;
        p["bag"]["items"][index.to_string()]["increaseTimes"] = json!(times + 1);
        json!({})
    } else {
        let fragment = row["fragmentId"]
            .as_i64()
            .ok_or(UpgradeError::InvalidData)?;
        let cost = cfg["UPGRADE_REQUIRED_FRAGMENT_COUNT"]
            .as_i64()
            .ok_or(UpgradeError::InvalidData)?;
        inventory::consume(&mut p, fragment, cost, now).map_err(|_| UpgradeError::Insufficient)?;
        let draw = below(1_000_000);
        if draw >= 1_000_000 {
            return Err(UpgradeError::InvalidData);
        }
        let success = (draw as f64) < (rate.min(1.0) * 1_000_000.0).round_ties_even();
        if success {
            p["bag"]["items"][index.to_string()]["star"] = json!(star + 1);
        }
        p["bag"]["items"][index.to_string()]["increaseTimes"] = json!(0);
        json!({"isSuccess":success})
    };
    *player = p;
    Ok(result)
}
pub fn upgrade(
    entities: &Entities,
    player: &mut Value,
    index: i64,
    typ: &str,
    increase: bool,
    now: i64,
) -> Result<Value, UpgradeError> {
    let mut rng = rand::rngs::OsRng;
    upgrade_with(entities, player, index, typ, increase, now, &mut |n| {
        rng.gen_range(0..n)
    })
}
