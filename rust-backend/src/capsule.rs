//! Capsule randomization, saving and composition with atomic inventory updates.
use crate::{
    inventory,
    inventory_grant::{self, Entities},
};
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
#[derive(Debug)]
pub enum CapsuleError {
    Invalid,
    Insufficient,
    Data,
}
fn index(v: &Value) -> Result<i64, CapsuleError> {
    let n = match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    };
    n.filter(|n| *n >= 0).ok_or(CapsuleError::Invalid)
}
fn item<'a>(p: &'a Value, idx: i64, now: i64) -> Result<&'a Value, CapsuleError> {
    let item = p
        .pointer("/bag/items")
        .and_then(|v| v.get(idx.to_string()))
        .ok_or(CapsuleError::Invalid)?;
    let exp = item["expireTime"].as_i64().unwrap_or(0);
    if exp != 0 && exp < now {
        return Err(CapsuleError::Invalid);
    }
    Ok(item)
}
fn consume(p: &mut Value, kind: i64, count: i64, now: i64) -> Result<(), CapsuleError> {
    inventory::consume(p, kind, count, now).map_err(|_| CapsuleError::Insufficient)
}
pub fn apply_with(
    entities: &Entities,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, CapsuleError> {
    let mut p = player.clone();
    let mut out = Map::new();
    if action == "resetCapsule" || action == "saveResetCapsule" {
        let idx = index(args.get("bagIndex").ok_or(CapsuleError::Invalid)?)?;
        let current = item(&p, idx, now)?.clone();
        let kind = current["kindId"].as_i64().ok_or(CapsuleError::Data)?;
        if entities.get(kind).map_err(|_| CapsuleError::Invalid)?["type"] != "capsule"
            || !(60001..=60006).contains(&kind)
        {
            return Err(CapsuleError::Invalid);
        }
        if action == "resetCapsule" {
            let i = (kind - 60001) as usize;
            consume(
                &mut p,
                101,
                [100000, 300000, 600000, 1500000, 3000000, 5000000][i],
                now,
            )?;
            consume(&mut p, 60007, [20, 50, 120, 300, 750, 2000][i], now)?;
            let rolled = inventory_grant::model(entities, kind, &json!({}), below)
                .map_err(|_| CapsuleError::Data)?;
            p["bag"]["items"][idx.to_string()]["cacheSkillInfo"] = rolled["skillInfo"].clone();
        } else {
            let save = args
                .get("isSave")
                .and_then(Value::as_bool)
                .ok_or(CapsuleError::Invalid)?;
            let cache = current["cacheSkillInfo"]
                .as_object()
                .filter(|v| !v.is_empty())
                .ok_or(CapsuleError::Invalid)?;
            if save {
                p["bag"]["items"][idx.to_string()]["skillInfo"] = Value::Object(cache.clone());
            }
            p["bag"]["items"][idx.to_string()]["cacheSkillInfo"] = json!({});
        }
    } else if action == "composeCapsule" {
        let kind = args
            .get("capsuleId")
            .and_then(Value::as_i64)
            .filter(|n| (60002..=60006).contains(n))
            .ok_or(CapsuleError::Invalid)?;
        let raw = args
            .get("bagIndexs")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty() && v.len() <= 500)
            .ok_or(CapsuleError::Invalid)?;
        let mut seen = HashSet::new();
        let mut keys = Vec::new();
        let mut actual = HashMap::new();
        for v in raw {
            let idx = index(v)?;
            if !seen.insert(idx) {
                return Err(CapsuleError::Invalid);
            }
            let current = item(&p, idx, now)?;
            let id = current["kindId"].as_i64().ok_or(CapsuleError::Data)?;
            *actual.entry(id).or_insert(0i64) += 1;
            keys.push(idx);
        }
        let mut expected = HashMap::new();
        expected.insert(kind - 1, if kind == 60006 { 3 } else { 5 });
        if kind == 60006 {
            expected.insert(60008, 1);
        }
        if actual != expected {
            return Err(CapsuleError::Invalid);
        }
        let coin = [500000, 1000000, 1500000, 3000000, 5000000][(kind - 60002) as usize];
        consume(&mut p, 101, coin, now)?;
        for idx in keys {
            let item = p
                .pointer_mut("/bag/items")
                .and_then(|v| v.get_mut(idx.to_string()))
                .ok_or(CapsuleError::Invalid)?;
            let left = item["count"].as_i64().ok_or(CapsuleError::Data)? - 1;
            if left < 0 {
                return Err(CapsuleError::Invalid);
            }
            if left == 0 {
                p["bag"]["items"]
                    .as_object_mut()
                    .ok_or(CapsuleError::Data)?
                    .shift_remove(&idx.to_string());
            } else {
                item["count"] = json!(left);
            }
        }
        inventory_grant::insert_with_random(entities, &mut p, kind, 1, &json!({}), now, below)
            .map_err(|_| CapsuleError::Data)?;
        out.insert(kind.to_string(), json!(1));
    } else {
        return Err(CapsuleError::Invalid);
    }
    *player = p;
    Ok(Value::Object(out))
}
pub fn apply(
    entities: &Entities,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, CapsuleError> {
    let mut rng = rand::rngs::OsRng;
    apply_with(entities, player, action, args, now, &mut |n| {
        rng.gen_range(0..n)
    })
}
