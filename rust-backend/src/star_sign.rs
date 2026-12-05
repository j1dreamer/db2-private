//! Atomic star-sign upgrades and decomposition.
use crate::{
    inventory,
    inventory_grant::{self, Entities},
    rewards::Rewards,
};
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
#[derive(Debug)]
pub enum SignError {
    Invalid,
    Insufficient,
    Data,
}
const SOUL: [[i64; 9]; 5] = [
    [1, 1, 2, 2, 3, 4, 5, 5, 6],
    [2, 2, 4, 4, 6, 8, 10, 10, 12],
    [4, 4, 8, 8, 12, 16, 20, 20, 24],
    [6, 6, 12, 12, 18, 24, 30, 30, 36],
    [8, 8, 16, 16, 24, 32, 40, 40, 50],
];
const STONE: [[i64; 9]; 5] = [
    [5, 5, 10, 10, 15, 20, 25, 25, 30],
    [10, 10, 20, 20, 30, 40, 50, 50, 60],
    [20, 20, 40, 40, 60, 80, 100, 100, 120],
    [30, 30, 60, 60, 90, 120, 150, 150, 180],
    [40, 40, 80, 80, 120, 160, 200, 200, 250],
];
fn idx(v: &Value) -> Result<i64, SignError> {
    let n = match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    };
    n.filter(|v| *v >= 0).ok_or(SignError::Invalid)
}
fn item<'a>(p: &'a Value, i: i64, now: i64) -> Result<&'a Value, SignError> {
    let item = p
        .pointer("/bag/items")
        .and_then(|v| v.get(i.to_string()))
        .ok_or(SignError::Invalid)?;
    let exp = item["expireTime"].as_i64().unwrap_or(0);
    if exp != 0 && exp < now {
        return Err(SignError::Invalid);
    }
    Ok(item)
}
fn info(entities: &Entities, item: &Value) -> Result<(i64, usize, i64), SignError> {
    let kind = item["kindId"].as_i64().ok_or(SignError::Data)?;
    let row = entities.get(kind).map_err(|_| SignError::Invalid)?;
    if row["type"] != "starSign" {
        return Err(SignError::Invalid);
    }
    let attr = row["extra"]["attr"].as_str().ok_or(SignError::Data)?;
    let soul = match attr {
        "critRate" => 61201,
        "incAtkRate" => 61202,
        "incHpRate" => 61203,
        "atkSpeedRate" => 61204,
        "cdSpeedRate" => 61205,
        "unDeBuffRate" => 61206,
        "ignoreCritRate" => 61207,
        "addMpRecoverRate" => 61208,
        "addHpRecoverRate" => 61209,
        "skipHitRate" => 61210,
        "hitReduceMpRate" => 61211,
        "ignoreUnDeBuffRate" => 61212,
        _ => return Err(SignError::Data),
    };
    let color = row["extra"]["color"]
        .as_u64()
        .filter(|v| (1..=5).contains(v))
        .ok_or(SignError::Data)? as usize
        - 1;
    Ok((kind, color, soul))
}
pub fn apply_with(
    rewards: &Rewards,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, SignError> {
    let mut p = player.clone();
    let mut result = json!({});
    if action == "upgradeStarSign" {
        let i = idx(args.get("bagIndex").ok_or(SignError::Invalid)?)?;
        let current = item(&p, i, now)?.clone();
        let (kind, color, soul) = info(&rewards.entities, &current)?;
        let level = current["level"]
            .as_i64()
            .filter(|n| *n >= 1)
            .ok_or(SignError::Data)?;
        let max = rewards
            .entities
            .constants()
            .pointer("/server/STAR_SIGN/CONSTS/MAX_LEVEL")
            .and_then(Value::as_i64)
            .ok_or(SignError::Data)?;
        if level >= max {
            return Err(SignError::Invalid);
        }
        let n = (level - 1) as usize;
        inventory::consume(
            &mut p,
            soul,
            *SOUL[color].get(n).ok_or(SignError::Data)?,
            now,
        )
        .map_err(|_| SignError::Insufficient)?;
        inventory::consume(
            &mut p,
            61001,
            *STONE[color].get(n).ok_or(SignError::Data)?,
            now,
        )
        .map_err(|_| SignError::Insufficient)?;
        let rolled = inventory_grant::model(&rewards.entities, kind, &json!({}), below)
            .map_err(|_| SignError::Data)?;
        let value = current["attrValue"].as_f64().ok_or(SignError::Data)?
            + rolled["attrValue"].as_f64().ok_or(SignError::Data)?;
        let rounded = format!("{value:.12}")
            .parse::<f64>()
            .map_err(|_| SignError::Data)?;
        p["bag"]["items"][i.to_string()]["attrValue"] = json!(rounded);
        p["bag"]["items"][i.to_string()]["level"] = json!(level + 1);
    } else if action == "decomposeStarSign" {
        let raw = args
            .get("bagIndexs")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty() && v.len() <= 500)
            .ok_or(SignError::Invalid)?;
        let mut seen = HashSet::new();
        let mut totals = Map::new();
        for value in raw {
            let i = idx(value)?;
            if !seen.insert(i) {
                return Err(SignError::Invalid);
            }
            let current = item(&p, i, now)?.clone();
            let (_, color, soul) = info(&rewards.entities, &current)?;
            let level = current["level"]
                .as_u64()
                .filter(|n| (1..=10).contains(n))
                .ok_or(SignError::Data)? as usize;
            let a = SOUL[color][..level - 1].iter().sum::<i64>();
            let b = STONE[color][..level - 1].iter().sum::<i64>();
            for (k, n) in [
                (61002, [2, 4, 8, 16, 30][color]),
                (soul, (a + 1) / 2),
                (61001, (b + 1) / 2),
            ] {
                let key = k.to_string();
                let old = totals.get(&key).and_then(Value::as_i64).unwrap_or(0);
                totals.insert(key, json!(old.checked_add(n).ok_or(SignError::Data)?));
            }
            let items = p
                .pointer_mut("/bag/items")
                .and_then(Value::as_object_mut)
                .ok_or(SignError::Data)?;
            let it = items.get_mut(&i.to_string()).ok_or(SignError::Invalid)?;
            let left = it["count"].as_i64().ok_or(SignError::Data)? - 1;
            if left < 0 {
                return Err(SignError::Invalid);
            }
            if left == 0 {
                items.shift_remove(&i.to_string());
            } else {
                it["count"] = json!(left);
            }
        }
        let mut entries = Vec::new();
        for (k, v) in totals {
            let n = v.as_i64().ok_or(SignError::Data)?;
            if n > 0 {
                entries.push(json!({"entityId":k.parse::<i64>().map_err(|_|SignError::Data)?,"count":n,"extra":{}}));
            }
        }
        result = rewards
            .grant(&mut p, &entries, now)
            .map_err(|_| SignError::Data)?;
    } else {
        return Err(SignError::Invalid);
    }
    *player = p;
    Ok(result)
}
pub fn apply(
    rewards: &Rewards,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, SignError> {
    let mut rng = rand::rngs::OsRng;
    apply_with(rewards, player, action, args, now, &mut |n| {
        rng.gen_range(0..n)
    })
}
