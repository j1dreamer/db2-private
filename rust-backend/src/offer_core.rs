//! Execution of an already-resolved event offer shop.
//! Shop selection, event links and network routes remain separate work.
use crate::{activity_config, inventory, rewards::Rewards};
use chrono::{Duration, TimeZone, Utc};
use serde_json::{json, Map, Value};

#[derive(Debug)]
pub enum OfferError {
    Invalid,
    Closed,
    Limit,
    Payment,
    Reward,
}

pub(crate) fn period(shop: &Value, now: i64) -> Result<i64, OfferError> {
    let start = shop["start"].as_i64().ok_or(OfferError::Invalid)?;
    let hours = shop
        .get("cycleHours")
        .map_or(Some(0), Value::as_i64)
        .filter(|v| *v >= 0)
        .ok_or(OfferError::Invalid)?;
    let step = hours.checked_mul(3600).ok_or(OfferError::Invalid)?;
    let offset = if step == 0 {
        0
    } else {
        now.div_euclid(1000)
            .checked_sub(start)
            .ok_or(OfferError::Invalid)?
            .div_euclid(step)
            .max(0)
            .checked_mul(step)
            .ok_or(OfferError::Invalid)?
    };
    start.checked_add(offset).ok_or(OfferError::Invalid)
}
fn key(player: &Value, shop: &Value, row: &Value, now: i64) -> Result<String, OfferError> {
    let id = row["id"].as_i64().ok_or(OfferError::Invalid)?;
    if shop["limitPeriod"].as_str().unwrap_or("event") == "daily" {
        Ok(format!(
            "{}:{id}",
            player["privateDay"].as_str().unwrap_or("")
        ))
    } else {
        Ok(format!("period:{}:{id}", period(shop, now)?))
    }
}
pub(crate) fn used(player: &Value, shop: &Value, row: &Value, now: i64) -> Result<i64, OfferError> {
    let shop_id = shop["id"].as_str().ok_or(OfferError::Invalid)?;
    let id = row["id"].as_i64().ok_or(OfferError::Invalid)?.to_string();
    let counts = &player["privateCommerce"]["offerCounts"][shop_id];
    let count = |k: &str| -> Result<Option<i64>, OfferError> {
        match counts.get(k) {
            Some(v) => Ok(Some(v.as_i64().ok_or(OfferError::Invalid)?)),
            None => Ok(None),
        }
    };
    if let Some(v) = count(&key(player, shop, row, now)?)? {
        return Ok(v);
    }
    if shop["limitPeriod"] == "daily" && player["privateDay"] == shop["dailyCarryDate"] {
        return Ok(count(&format!("period:{}:{id}", period(shop, now)?))?
            .or(count(&id)?)
            .unwrap_or(0));
    }
    if shop["limitPeriod"].as_str().unwrap_or("event") == "event"
        && period(shop, now)?
            == shop
                .get("legacyEventStart")
                .map_or_else(|| shop["start"].as_i64(), Value::as_i64)
                .ok_or(OfferError::Invalid)?
    {
        return Ok(count(&id)?.unwrap_or(0));
    }
    Ok(0)
}
pub(crate) fn rewards_for(shop: &Value, row: &Value, now: i64) -> Result<Vec<Value>, OfferError> {
    let mut result = row["rewards"]
        .as_array()
        .cloned()
        .ok_or(OfferError::Invalid)?;
    if shop["kind"] == "newHero"
        && row["rotationRewards"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    {
        let heroes = shop["heroes"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or(OfferError::Invalid)?;
        let start = shop["start"].as_i64().ok_or(OfferError::Invalid)?;
        let today = Utc
            .timestamp_millis_opt(now)
            .single()
            .ok_or(OfferError::Invalid)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(OfferError::Invalid)?
            .date_naive();
        let first = Utc
            .timestamp_opt(start, 0)
            .single()
            .ok_or(OfferError::Invalid)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(OfferError::Invalid)?
            .date_naive();
        let i = (today - first).num_days().max(0) as usize % heroes.len();
        let item = row["rotationRewards"]
            .as_array()
            .and_then(|v| v.get(i))
            .ok_or(OfferError::Invalid)?
            .clone();
        if result.is_empty() {
            return Err(OfferError::Invalid);
        }
        result[0] = item;
    }
    Ok(result)
}
pub(crate) fn hero_id(shop: &Value, now: i64) -> Result<i64, OfferError> {
    let heroes = shop["heroes"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or(OfferError::Invalid)?;
    let start = shop["start"].as_i64().ok_or(OfferError::Invalid)?;
    let today = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(OfferError::Invalid)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(OfferError::Invalid)?
        .date_naive();
    let first = Utc
        .timestamp_opt(start, 0)
        .single()
        .ok_or(OfferError::Invalid)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(OfferError::Invalid)?
        .date_naive();
    let index = (today - first).num_days().max(0) as usize % heroes.len();
    heroes[index].as_i64().ok_or(OfferError::Invalid)
}
fn finalize(
    rewards: &Rewards,
    player: &mut Value,
    shop: &Value,
    row: &Value,
    now: i64,
    amount: i64,
) -> Result<Value, OfferError> {
    let result = rewards
        .grant(player, &rewards_for(shop, row, now)?, now)
        .map_err(|_| OfferError::Reward)?;
    if player.get("privateCommerce").is_none() {
        player["privateCommerce"] = json!({});
    }
    let k = key(player, shop, row, now)?;
    let shop_id = shop["id"].as_str().ok_or(OfferError::Invalid)?;
    let commerce = player["privateCommerce"]
        .as_object_mut()
        .ok_or(OfferError::Invalid)?;
    let all = commerce
        .entry("offerCounts")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(OfferError::Invalid)?;
    all.entry(shop_id)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(OfferError::Invalid)?
        .insert(k, json!(amount.checked_add(1).ok_or(OfferError::Invalid)?));
    Ok(result)
}
pub fn buy(
    rewards: &Rewards,
    player: &mut Value,
    shop: &Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, OfferError> {
    let id = match action {
        "buyGemGoods" => args.get("id"),
        "costTopUpPoint" => args.get("goodsId"),
        _ => None,
    }
    .and_then(Value::as_i64)
    .filter(|n| (1..=2_000_000_000).contains(n))
    .ok_or(OfferError::Invalid)?;
    let row = shop["rows"]
        .as_array()
        .ok_or(OfferError::Invalid)?
        .iter()
        .find(|r| r["id"].as_i64() == Some(id))
        .ok_or(OfferError::Invalid)?;
    if !activity_config::is_open(shop, now).map_err(|_| OfferError::Invalid)?
        || row["enabled"] != true
    {
        return Err(OfferError::Closed);
    }
    let count = used(player, shop, row, now)?;
    let limit = row["limit"].as_i64().ok_or(OfferError::Invalid)?;
    if count >= limit {
        return Err(OfferError::Limit);
    }
    let price = row["price"]
        .as_i64()
        .filter(|n| (1..=1_000_000_000).contains(n))
        .ok_or(OfferError::Invalid)?;
    let currency = match row["currency"].as_str() {
        Some("gem")
            if action == "buyGemGoods"
                && args.get("costGem").and_then(Value::as_i64) == Some(price) =>
        {
            102
        }
        Some("voucher") if action == "costTopUpPoint" => 2,
        _ => return Err(OfferError::Invalid),
    };
    let mut copy = player.clone();
    inventory::consume(&mut copy, currency, price, now).map_err(|_| OfferError::Payment)?;
    let result = finalize(rewards, &mut copy, shop, row, now, count)?;
    if copy.get("buyGoodsTimesMap").is_none() {
        copy["buyGoodsTimesMap"] = json!({});
    }
    let counters = copy["buyGoodsTimesMap"]
        .as_object_mut()
        .ok_or(OfferError::Invalid)?;
    let k = id.to_string();
    let old = counters
        .get(&k)
        .map_or(Some(0), Value::as_i64)
        .ok_or(OfferError::Invalid)?;
    counters.insert(k, json!(old.checked_add(1).ok_or(OfferError::Invalid)?));
    *player = copy;
    Ok(result)
}
pub fn claim_free(
    rewards: &Rewards,
    player: &mut Value,
    shop: &Value,
    index: usize,
    now: i64,
) -> Result<Value, OfferError> {
    if !activity_config::is_open(shop, now).map_err(|_| OfferError::Invalid)? {
        return Err(OfferError::Closed);
    }
    let row = shop["rows"]
        .as_array()
        .ok_or(OfferError::Invalid)?
        .iter()
        .filter(|r| r["enabled"] == true)
        .nth(index)
        .ok_or(OfferError::Invalid)?;
    let count = used(player, shop, row, now)?;
    let limit = row["limit"].as_i64().ok_or(OfferError::Invalid)?;
    if row["currency"] != "free" || count >= limit {
        return Err(OfferError::Limit);
    }
    let mut copy = player.clone();
    let result = finalize(rewards, &mut copy, shop, row, now, count)?;
    *player = copy;
    Ok(result)
}
