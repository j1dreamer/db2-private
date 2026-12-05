//! Atomic execution of already-resolved private exchange offers.
//! Catalog resolution and the exchange RPC remain separate, unported work.
use crate::{activity_config, drops, inventory, rewards::Rewards};
use chrono::{Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ExchangeError {
    Invalid,
    Closed,
    Limit,
    Payment,
    Reward,
}

pub fn buy(
    rewards: &Rewards,
    player: &mut Value,
    name: &str,
    config: &Value,
    id: i64,
    now: i64,
) -> Result<Value, ExchangeError> {
    if !matches!(
        name,
        "exchange"
            | "exchange2"
            | "exchange4"
            | "privateGuild"
            | "privateRuins"
            | "privateTicketExchange"
            | "privateResourceExchange"
            | "spWishExchange"
    ) || id < 1
        || id > 1_000_000_000
    {
        return Err(ExchangeError::Invalid);
    }
    let mut window = config.clone();
    let obj = window.as_object_mut().ok_or(ExchangeError::Invalid)?;
    obj.entry("start").or_insert(json!(0));
    obj.entry("end").or_insert(json!(4_102_444_800i64));
    if !activity_config::is_open(&window, now).map_err(|_| ExchangeError::Invalid)? {
        return Err(ExchangeError::Closed);
    }
    let row = config["list"]
        .as_array()
        .ok_or(ExchangeError::Invalid)?
        .iter()
        .find(|r| r["id"].as_i64() == Some(id))
        .ok_or(ExchangeError::Invalid)?;
    let max = row["maxBuyTimes"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or(ExchangeError::Invalid)?;
    let costs = drops::description(&row["needDesc"]).map_err(|_| ExchangeError::Invalid)?;
    let grants = drops::description(&row["getDesc"]).map_err(|_| ExchangeError::Invalid)?;
    if costs.iter().any(|r| r["entityId"] == 1) && (grants.len() != 1 || grants[0]["entityId"] != 2)
    {
        return Err(ExchangeError::Invalid);
    }
    let mut p = player.clone();
    let commerce = p["privateCommerce"]
        .as_object_mut()
        .ok_or(ExchangeError::Invalid)?;
    let (bucket, key) = match config["limitPeriod"].as_str().unwrap_or("daily") {
        "daily" => (
            commerce
                .get_mut("counts")
                .and_then(Value::as_object_mut)
                .ok_or(ExchangeError::Invalid)?,
            format!("{name}:{id}"),
        ),
        "weekly" => {
            let local = Utc
                .timestamp_millis_opt(now)
                .single()
                .ok_or(ExchangeError::Invalid)?
                .checked_add_signed(Duration::hours(7))
                .ok_or(ExchangeError::Invalid)?;
            let monday = local
                .date_naive()
                .checked_sub_signed(Duration::days(local.weekday().num_days_from_monday() as i64))
                .ok_or(ExchangeError::Invalid)?
                .format("%Y-%m-%d")
                .to_string();
            let weeks = commerce
                .entry("weeklyCounts")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or(ExchangeError::Invalid)?;
            (
                weeks
                    .entry(monday)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(ExchangeError::Invalid)?,
                format!("{name}:{id}"),
            )
        }
        "event" => {
            let start = window["start"].as_i64().ok_or(ExchangeError::Invalid)?;
            let step = match window["repeat"].as_str().unwrap_or("none") {
                "none" => 0,
                "daily" => 86_400,
                "weekly" => 604_800,
                _ => return Err(ExchangeError::Invalid),
            };
            let offset = if step == 0 {
                0
            } else {
                now.div_euclid(1000)
                    .checked_sub(start)
                    .ok_or(ExchangeError::Invalid)?
                    .div_euclid(step)
                    .max(0)
                    .checked_mul(step)
                    .ok_or(ExchangeError::Invalid)?
            };
            let cycle = start.checked_add(offset).ok_or(ExchangeError::Invalid)?;
            let scope = if let Some(banner) =
                config["privateBannerId"].as_str().filter(|s| !s.is_empty())
            {
                format!("{name}:banner:{banner}")
            } else {
                format!("{name}:{cycle}")
            };
            let events = commerce
                .entry("eventCounts")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or(ExchangeError::Invalid)?;
            (
                events
                    .entry(scope)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(ExchangeError::Invalid)?,
                id.to_string(),
            )
        }
        _ => return Err(ExchangeError::Invalid),
    };
    let used = bucket
        .get(&key)
        .map_or(Some(0), Value::as_i64)
        .ok_or(ExchangeError::Invalid)?;
    if used >= max {
        return Err(ExchangeError::Limit);
    }
    bucket.insert(
        key.clone(),
        json!(used.checked_add(1).ok_or(ExchangeError::Invalid)?),
    );
    for cost in costs {
        inventory::consume(
            &mut p,
            cost["entityId"].as_i64().ok_or(ExchangeError::Invalid)?,
            cost["count"].as_i64().ok_or(ExchangeError::Invalid)?,
            now,
        )
        .map_err(|_| ExchangeError::Payment)?;
    }
    let result = rewards
        .grant(&mut p, &grants, now)
        .map_err(|_| ExchangeError::Reward)?;
    *player = p;
    Ok(result)
}
