//! Validated, atomic sale of a list of inventory slots.
use crate::inventory_grant::Entities;
use num_bigint::BigInt;
use serde_json::{json, Map, Number, Value};
use std::{collections::HashSet, str::FromStr};
#[derive(Debug)]
pub enum SellError {
    InvalidList,
    InvalidItem,
    Forbidden,
    Insufficient,
    Data,
}
fn idx(v: &Value) -> Result<i64, SellError> {
    let n = match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    };
    n.filter(|v| *v >= 0).ok_or(SellError::InvalidList)
}
pub fn sell(
    entities: &Entities,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, SellError> {
    let keys = args
        .get("bagIndexs")
        .and_then(Value::as_array)
        .filter(|v| !v.is_empty() && v.len() <= 500)
        .ok_or(SellError::InvalidList)?;
    let counts = args
        .get("itemCounts")
        .and_then(Value::as_array)
        .filter(|v| v.len() == keys.len())
        .ok_or(SellError::InvalidList)?;
    let mut seen = HashSet::new();
    let mut planned = Vec::new();
    let mut gain = BigInt::from(0);
    for (key, count) in keys.iter().zip(counts) {
        let i = idx(key)?;
        if !seen.insert(i) {
            return Err(SellError::InvalidList);
        }
        let count = count
            .as_i64()
            .filter(|v| (1..=1_000_000_000).contains(v))
            .ok_or(SellError::InvalidList)?;
        let item = player
            .pointer("/bag/items")
            .and_then(|v| v.get(i.to_string()))
            .ok_or(SellError::InvalidItem)?;
        let expiry = item["expireTime"].as_i64().unwrap_or(0);
        if expiry != 0 && expiry < now {
            return Err(SellError::InvalidItem);
        }
        let kind = item["kindId"].as_i64().ok_or(SellError::Data)?;
        let row = entities.get(kind).map_err(|_| SellError::InvalidItem)?;
        let typ = row["type"].as_str().ok_or(SellError::Data)?;
        let price = row["price"].as_i64().ok_or(SellError::Data)?;
        if typ == "money" || typ == "box" || price <= 0 {
            return Err(SellError::Forbidden);
        }
        let quantity = item["count"].as_i64().ok_or(SellError::Data)?;
        if quantity < count {
            return Err(SellError::Insufficient);
        }
        gain += BigInt::from(price) * BigInt::from(count);
        planned.push((i, quantity - count));
    }
    let coin = player["coin"].as_number().ok_or(SellError::Data)?;
    let balance = BigInt::from_str(&coin.to_string()).map_err(|_| SellError::Data)? + &gain;
    let mut p = player.clone();
    let items = p
        .pointer_mut("/bag/items")
        .and_then(Value::as_object_mut)
        .ok_or(SellError::Data)?;
    for (i, left) in planned {
        let key = i.to_string();
        if left == 0 {
            items.shift_remove(&key);
        } else {
            items.get_mut(&key).ok_or(SellError::Data)?["count"] = json!(left);
        }
    }
    p["coin"] = Value::Number(Number::from_str(&balance.to_string()).map_err(|_| SellError::Data)?);
    let out = Value::Number(Number::from_str(&gain.to_string()).map_err(|_| SellError::Data)?);
    *player = p;
    Ok(json!({"101":out}))
}
