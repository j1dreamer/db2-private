//! Atomic private goods purchases against a server-resolved offer.
//! The offer catalog and its network routes are not yet connected.
use crate::{activity_config, drops, inventory, rewards::Rewards};
use serde_json::{json, Map, Value};

#[derive(Debug)]
pub enum GoodsError {
    Invalid,
    Closed,
    Limit,
    Payment,
    Reward,
}

pub fn buy(
    rewards: &Rewards,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    offer: &Value,
    now: i64,
) -> Result<Value, GoodsError> {
    let id = match action {
        "buyGemGoods" => args.get("id"),
        "costTopUpPoint" | "costTopUpPoint2" => args.get("goodsId"),
        _ => return Err(GoodsError::Invalid),
    }
    .and_then(Value::as_i64)
    .filter(|v| (1..=1_000_000_000).contains(v))
    .ok_or(GoodsError::Invalid)?;
    if action == "costTopUpPoint2" {
        return Err(GoodsError::Invalid);
    }
    let mut window = offer.clone();
    let obj = window.as_object_mut().ok_or(GoodsError::Invalid)?;
    obj.entry("start").or_insert(json!(0));
    obj.entry("end").or_insert(json!(4_102_444_800i64));
    if !activity_config::is_open(&window, now).map_err(|_| GoodsError::Invalid)? {
        return Err(GoodsError::Closed);
    }
    let limit = offer["limit"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or(GoodsError::Invalid)?;
    let price = offer["cost"]
        .as_i64()
        .filter(|v| (0..=1_000_000_000).contains(v))
        .ok_or(GoodsError::Invalid)?;
    let points = offer["point"]
        .as_i64()
        .filter(|v| (0..=1_000_000_000).contains(v))
        .ok_or(GoodsError::Invalid)?;
    let mut p = player.clone();
    let key = format!("goods:{id}");
    let counts = p["privateCommerce"]["counts"]
        .as_object_mut()
        .ok_or(GoodsError::Invalid)?;
    let used = counts
        .get(&key)
        .map_or(Some(0), Value::as_i64)
        .ok_or(GoodsError::Invalid)?;
    if used >= limit {
        return Err(GoodsError::Limit);
    }
    counts.insert(key, json!(used.checked_add(1).ok_or(GoodsError::Invalid)?));
    if action == "buyGemGoods" {
        if offer["allowGem"] == false
            || args.get("costGem").and_then(Value::as_i64) != Some(price)
            || price < 1
        {
            return Err(GoodsError::Invalid);
        }
        inventory::consume(&mut p, 102, price, now).map_err(|_| GoodsError::Payment)?;
    } else {
        inventory::consume(&mut p, 2, points, now).map_err(|_| GoodsError::Payment)?;
    }
    if let Some((field, days)) = match id {
        901 => Some(("weekCardExpire", 7)),
        902 => Some(("monthCardExpire", 30)),
        903 => Some(("bigMonthCardExpire", 30)),
        904 => Some(("yearCardExpire", 365)),
        _ => None,
    } {
        let current = p
            .get(field)
            .map_or(Some(0), Value::as_i64)
            .ok_or(GoodsError::Invalid)?;
        let expiry = current
            .max(now)
            .checked_add(days * 86_400_000)
            .ok_or(GoodsError::Invalid)?;
        p[field] = json!(expiry);
    }
    let entries = drops::description(&offer["rewards"]).map_err(|_| GoodsError::Invalid)?;
    let result = rewards
        .grant(&mut p, &entries, now)
        .map_err(|_| GoodsError::Reward)?;
    let purchases = p["buyGoodsTimesMap"]
        .as_object_mut()
        .ok_or(GoodsError::Invalid)?;
    let id_key = id.to_string();
    let previous = purchases
        .get(&id_key)
        .map_or(Some(0), Value::as_i64)
        .ok_or(GoodsError::Invalid)?;
    purchases.insert(
        id_key,
        json!(previous.checked_add(1).ok_or(GoodsError::Invalid)?),
    );
    *player = p;
    Ok(result)
}
