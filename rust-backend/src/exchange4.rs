//! Server-owned catalog and transactional purchase path for exchange4.
use crate::{activity_config, activity_config::description, rewards::Rewards, storage::WriteError};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

fn read(tx: &Transaction<'_>) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key='economy:exchanges'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}

pub fn load(tx: &Transaction<'_>) -> Result<Value, WriteError> {
    load_named(tx, "exchange4")
}

pub fn load_named(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    load_named_at(tx, name, 0)
}

pub fn load_named_at(tx: &Transaction<'_>, name: &str, now: i64) -> Result<Value, WriteError> {
    let mut cfg = match name {
        "exchange4" => {
            json!({"moneyId":105,"list":[{"id":1,"entityId":23001,"count":10,"price":100,"maxBuyTimes":5,"extra":{}}]})
        }
        "exchange" => {
            json!({"enabled":false,"moneyId":113,"list":[{"id":1,"entityId":20001,"count":5,"price":1,"maxBuyTimes":10,"extra":{}}]})
        }
        "privateGuild" => {
            json!({"moneyId":107,"exchangeId":1,"name":"Vật phẩm bang","isDreamExchange":false,"list":[{"id":1,"entityId":21001,"count":5,"price":100,"maxBuyTimes":5,"extra":{}}]})
        }
        "privateRuins" => {
            json!({"moneyId":93,"exchangeId":2,"name":"Ancient Ruins Exchange","limitPeriod":"event","isDreamExchange":true,"enabled":true,"list":[{"id":2,"entityId":724,"count":1,"price":200,"maxBuyTimes":10,"extra":{}},{"id":4,"entityId":60005,"count":1,"price":150,"maxBuyTimes":5,"extra":{}},{"id":5,"entityId":60006,"count":1,"price":666,"maxBuyTimes":3,"extra":{}},{"id":6,"entityId":60007,"count":2000,"price":100,"maxBuyTimes":20,"extra":{}}]})
        }
        _ => return Err(WriteError::Rejected),
    };
    let edits = read(tx)?;
    if let Some(edit) = edits.get(name) {
        cfg.as_object_mut()
            .ok_or(WriteError::Rejected)?
            .extend(edit.as_object().ok_or(WriteError::Rejected)?.clone());
    }
    if name == "privateRuins" {
        let dream: Option<String> = tx
            .query_row(
                "SELECT data FROM ops_records WHERE key='activity:dream'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let dream = dream
            .map(|s| serde_json::from_str::<Value>(&s).map_err(WriteError::from))
            .transpose()?
            .unwrap_or_else(|| json!({}));
        if dream.get("start").is_some() {
            let w = crate::custom_event_rules::window(&dream, now.div_euclid(1000))
                .map_err(|_| WriteError::Rejected)?;
            cfg["start"] = json!(w.start);
            cfg["end"] = json!(w.end);
            cfg["repeat"] = json!("none");
            cfg["until"] = json!(0);
            cfg["enabled"] = json!(cfg["enabled"].as_bool().unwrap_or(true) && w.active);
        } else if now > 0 {
            let local = chrono::Utc
                .timestamp_millis_opt(now)
                .single()
                .ok_or(WriteError::Rejected)?
                .checked_add_signed(chrono::Duration::hours(7))
                .ok_or(WriteError::Rejected)?;
            let monday = local
                .date_naive()
                .checked_sub_signed(chrono::Duration::days(
                    local.weekday().num_days_from_monday() as i64,
                ))
                .ok_or(WriteError::Rejected)?;
            let start = monday
                .and_hms_opt(0, 0, 0)
                .ok_or(WriteError::Rejected)?
                .and_utc()
                .timestamp();
            cfg["start"] = json!(start);
            cfg["end"] = json!(start.checked_add(604800).ok_or(WriteError::Rejected)?);
            cfg["repeat"] = json!("none");
            cfg["until"] = json!(0);
        }
        cfg["limitPeriod"] = json!("event");
        cfg["privateDreamLinked"] = json!(true);
    }
    Ok(cfg)
}

pub fn refresh(p: &mut Value, cfg: &Value, now: i64) -> Result<(), WriteError> {
    refresh_named(p, cfg, "exchange4", now)
}

pub fn refresh_named(p: &mut Value, cfg: &Value, name: &str, now: i64) -> Result<(), WriteError> {
    let mut value = cfg.clone();
    let mut window = cfg.clone();
    let object = window.as_object_mut().ok_or(WriteError::Rejected)?;
    object.entry("start").or_insert(json!(0));
    object.entry("end").or_insert(json!(4_102_444_800i64));
    let active = activity_config::is_open(&window, now).map_err(|_| WriteError::Rejected)?;
    let period = cfg["limitPeriod"].as_str().unwrap_or("daily");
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
    if period == "weekly" && cfg.get("start").is_none() {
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

    if name == "exchange" && !active {
        p["activity"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .insert(name.into(), Value::Null);
        return Ok(());
    }

    let commerce = p
        .get_mut("privateCommerce")
        .and_then(Value::as_object_mut)
        .ok_or(WriteError::Rejected)?;
    let (bucket, prefix) = match period {
        "daily" => (
            commerce
                .get_mut("counts")
                .and_then(Value::as_object_mut)
                .ok_or(WriteError::Rejected)?,
            None,
        ),
        "weekly" => {
            let monday = local
                .date_naive()
                .checked_sub_signed(Duration::days(local.weekday().num_days_from_monday() as i64))
                .ok_or(WriteError::Rejected)?
                .format("%Y-%m-%d")
                .to_string();
            let weeks = commerce
                .entry("weeklyCounts")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or(WriteError::Rejected)?;
            (
                weeks
                    .entry(monday)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(WriteError::Rejected)?,
                None,
            )
        }
        "event" => {
            let scope = format!(
                "{name}:{}",
                crate::custom_event_rules::window(&window, now.div_euclid(1000))
                    .map_err(|_| WriteError::Rejected)?
                    .start
            );
            let events = commerce
                .entry("eventCounts")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or(WriteError::Rejected)?;
            (
                events
                    .entry(scope)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(WriteError::Rejected)?,
                Some("event"),
            )
        }
        _ => return Err(WriteError::Rejected),
    };
    for row in value["list"].as_array_mut().ok_or(WriteError::Rejected)? {
        let id = row["id"].as_i64().ok_or(WriteError::Rejected)?;
        let key = if prefix.is_some() {
            id.to_string()
        } else {
            format!("{name}:{id}")
        };
        row["buyTimes"] = json!(bucket
            .get(&key)
            .map_or(Some(0), Value::as_i64)
            .ok_or(WriteError::Rejected)?);
    }
    let object = value.as_object_mut().ok_or(WriteError::Rejected)?;
    object.insert("start_time".into(), json!(start));
    object.insert("end_time".into(), json!(end));
    object.entry("name").or_insert(json!(name));
    object
        .entry("desc")
        .or_insert(json!("Vật phẩm đổi trong server riêng"));
    object.entry("resId").or_insert(json!(126));
    object.entry("priority").or_insert(json!(300));
    if name == "privateGuild" || name == "privateRuins" {
        if name == "privateRuins" && !active {
            value["isDreamExchange"] = json!(false);
        }
        p["activity"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .entry("exchangeMap")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .insert(
                cfg["exchangeId"]
                    .as_i64()
                    .ok_or(WriteError::Rejected)?
                    .to_string(),
                value,
            );
    } else {
        p["activity"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .insert(name.into(), value);
    }
    Ok(())
}

pub fn buy(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    buy_named(
        tx,
        p,
        rewards,
        args,
        "exchange4",
        "logic.playerHandler.exchange4Buy",
        now,
    )
}

pub fn buy_named(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    name: &str,
    route: &str,
    now: i64,
) -> Result<Value, WriteError> {
    let id = args
        .get("id")
        .and_then(Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or(WriteError::Rejected)?;
    let cfg = load_named_at(tx, name, now)?;
    let money = cfg["moneyId"].as_i64().ok_or(WriteError::Rejected)?;
    let mut resolved = cfg.clone();
    for row in resolved["list"]
        .as_array_mut()
        .ok_or(WriteError::Rejected)?
    {
        let price = row["price"].as_i64().ok_or(WriteError::Rejected)?;
        let grant = json!([{"entityId":row["entityId"],"count":row["count"],"extra":row.get("extra").cloned().unwrap_or_else(|| json!({}))}]);
        row["needDesc"] = json!(format!("{money}x{price}"));
        row["getDesc"] = json!(description(&grant).map_err(|_| WriteError::Rejected)?);
    }
    let counts = crate::exchange_core::buy(rewards, p, name, &resolved, id, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh_named(p, &cfg, name, now)?;
    crate::offer_catalog::refresh_all(tx, p, rewards, now)?;
    let player = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_exchange',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":player,"route":route,"id":id}).to_string()
        ],
    )?;
    Ok(counts)
}

pub fn buy_dream_or_guild(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let group = args
        .get("exchangeId")
        .and_then(Value::as_i64)
        .filter(|v| (1..=2).contains(v))
        .ok_or(WriteError::Rejected)?;
    let name = if group == 1 {
        "privateGuild"
    } else {
        "privateRuins"
    };
    if name == "privateGuild" && p.get("guildId").and_then(Value::as_i64).unwrap_or(0) <= 0 {
        return Err(WriteError::Rejected);
    }
    buy_named(
        tx,
        p,
        rewards,
        args,
        name,
        "logic.playerHandler.exchange",
        now,
    )
}
