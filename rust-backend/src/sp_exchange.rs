//! SP banner exchange, including legacy offers and per-banner purchase limits.
use crate::{activity_config, activity_config::description, rewards::Rewards, storage::WriteError};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
fn read(tx: &Transaction<'_>, key: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row("SELECT data FROM ops_records WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
pub fn load(tx: &Transaction<'_>, now: i64) -> Result<Value, WriteError> {
    let edits = read(tx, "economy:exchanges")?;
    let mut cfg = json!({"moneyId":116,"list":[{"id":1,"entityId":120,"count":1,"price":100,"maxBuyTimes":3,"extra":{}}]});
    if let Some(edit) = edits.get("spWishExchange") {
        cfg.as_object_mut()
            .ok_or(WriteError::Rejected)?
            .extend(edit.as_object().ok_or(WriteError::Rejected)?.clone());
    }
    let banners = read(tx, "sp-banners")?;
    let configured = banners
        .get("banners")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (_, active) = crate::sp_banner::current(tx, now)?;
    if let Some(b) = active {
        if b.get("exchange").is_some() {
            cfg.as_object_mut().ok_or(WriteError::Rejected)?.extend(
                b["exchange"]
                    .as_object()
                    .ok_or(WriteError::Rejected)?
                    .clone(),
            );
            cfg["start"] = b["start"].clone();
            cfg["end"] = b["end"].clone();
            cfg["repeat"] = json!("none");
            cfg["until"] = json!(0);
            cfg["limitPeriod"] = json!("event");
            cfg["privateBannerId"] = b["id"].clone();
        }
    } else if configured.iter().any(|b| b.get("exchange").is_some()) {
        cfg["enabled"] = json!(false);
    }
    Ok(cfg)
}
fn period(p: &mut Value, cfg: &Value, now: i64) -> Result<(String, String), WriteError> {
    let commerce = p["privateCommerce"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(WriteError::Rejected)?;
    let (field, scope) = match cfg["limitPeriod"].as_str().unwrap_or("daily") {
        "daily" => ("counts", String::new()),
        "weekly" => {
            let d = local
                .date_naive()
                .checked_sub_signed(Duration::days(local.weekday().num_days_from_monday() as i64))
                .ok_or(WriteError::Rejected)?;
            ("weeklyCounts", d.format("%Y-%m-%d").to_string())
        }
        "event" => {
            let scope = if let Some(id) = cfg["privateBannerId"].as_str().filter(|s| !s.is_empty())
            {
                format!("spWishExchange:banner:{id}")
            } else {
                let w = crate::custom_event_rules::window(cfg, now.div_euclid(1000))
                    .map_err(|_| WriteError::Rejected)?;
                format!("spWishExchange:{}", w.start)
            };
            ("eventCounts", scope)
        }
        _ => return Err(WriteError::Rejected),
    };
    if field != "counts" {
        commerce
            .entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .entry(scope.clone())
            .or_insert_with(|| json!({}));
    }
    Ok((field.into(), scope))
}
fn bucket<'a>(
    p: &'a mut Value,
    field: &str,
    scope: &str,
) -> Result<&'a mut Map<String, Value>, WriteError> {
    let v = &mut p["privateCommerce"][field];
    let v = if field == "counts" { v } else { &mut v[scope] };
    v.as_object_mut().ok_or(WriteError::Rejected)
}
pub fn refresh(p: &mut Value, cfg: &Value, now: i64) -> Result<(), WriteError> {
    let (field, scope) = period(p, cfg, now)?;
    let mut value = cfg.clone();
    let mut window = cfg.clone();
    window
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .entry("start")
        .or_insert(json!(0));
    window
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .entry("end")
        .or_insert(json!(4_102_444_800i64));
    let active = activity_config::is_open(&window, now).map_err(|_| WriteError::Rejected)?;
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(WriteError::Rejected)?;
    let day = now
        .checked_add(25_200_000)
        .and_then(|v| v.div_euclid(86_400_000).checked_mul(86_400_000))
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(WriteError::Rejected)?;
    let mut start = day;
    let mut end = day.checked_add(86_400_000).ok_or(WriteError::Rejected)?;
    if cfg["limitPeriod"] == "weekly" && cfg.get("start").is_none() {
        start = day
            .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
            .ok_or(WriteError::Rejected)?;
        end = start.checked_add(604_800_000).ok_or(WriteError::Rejected)?;
    }
    if cfg.get("start").is_some() {
        let w = crate::custom_event_rules::window(&window, now.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        start = w.start.checked_mul(1000).ok_or(WriteError::Rejected)?;
        end = w.end.checked_mul(1000).ok_or(WriteError::Rejected)?;
    }
    if !active {
        start = 0;
        end = 1;
    }
    let counts = bucket(p, &field, &scope)?;
    for row in value["list"].as_array_mut().ok_or(WriteError::Rejected)? {
        let id = row["id"].as_i64().ok_or(WriteError::Rejected)?;
        let key = if field == "eventCounts" {
            id.to_string()
        } else {
            format!("spWishExchange:{id}")
        };
        row["buyTimes"] = json!(counts
            .get(&key)
            .map_or(Some(0), Value::as_i64)
            .ok_or(WriteError::Rejected)?);
    }
    let obj = value.as_object_mut().ok_or(WriteError::Rejected)?;
    obj.insert("start_time".into(), json!(start));
    obj.insert("end_time".into(), json!(end));
    obj.entry("name").or_insert(json!("spWishExchange"));
    obj.entry("desc")
        .or_insert(json!("Vật phẩm đổi trong server riêng"));
    obj.entry("resId").or_insert(json!(126));
    obj.entry("priority").or_insert(json!(300));
    p["activity"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert("spWishExchange".into(), value);
    Ok(())
}
pub fn buy(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let id = args
        .get("id")
        .and_then(Value::as_i64)
        .filter(|v| *v > 0)
        .ok_or(WriteError::Rejected)?;
    let cfg = load(tx, now)?;
    let money = cfg["moneyId"].as_i64().ok_or(WriteError::Rejected)?;
    let mut transformed = cfg.clone();
    for row in transformed["list"]
        .as_array_mut()
        .ok_or(WriteError::Rejected)?
    {
        let price = row["price"].as_i64().ok_or(WriteError::Rejected)?;
        let reward = json!([{"entityId":row["entityId"],"count":row["count"],"extra":row.get("extra").cloned().unwrap_or_else(||json!({}))}]);
        row["needDesc"] = json!(format!("{money}x{price}"));
        row["getDesc"] = json!(description(&reward).map_err(|_| WriteError::Rejected)?);
    }
    let counts = crate::exchange_core::buy(rewards, p, "spWishExchange", &transformed, id, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh(p, &cfg, now)?;
    crate::offer_catalog::refresh_all(tx, p, rewards, now)?;
    let player = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_exchange',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":player,"route":"logic.playerHandler.spWishExchangeBuy","id":id})
                .to_string()
        ],
    )?;
    Ok(counts)
}
