//! Default and web-edited catalogs for the three exchange2 shop sections.
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

#[derive(Debug)]
pub enum CatalogError {
    Invalid,
    Database,
    Json,
}

fn dragon_resources() -> Vec<Value> {
    [
        (90090, "86x100", "121x60", 10),
        (90091, "87x100", "121x50", 10),
        (90092, "352x1", "121x20", 10),
        (90093, "85x1", "121x60", 5),
        (90094, "60007x200", "121x10", 100),
        (90095, "60004x1", "121x100", 5),
        (90096, "60003x1", "121x30", 5),
        (90097, "731x1", "121x40", 5),
        (90098, "351_id_90000010x1", "121x20", 10),
    ]
    .into_iter()
    .map(|(id, get, need, max)| json!({"id":id,"getDesc":get,"needDesc":need,"maxBuyTimes":max}))
    .collect()
}

pub fn resolve(edits: &Value) -> Result<Value, CatalogError> {
    let edits = edits.as_object().ok_or(CatalogError::Invalid)?;
    let mut ticket:Vec<Value>=[(119,10,10,100),(120,10,10,100),(91,10,10,100),(92,10,10,100),(61003,10,10,100)].into_iter().enumerate().map(|(i,(id,count,price,max))|json!({"id":90001+i,"getDesc":format!("{id}x{count}"),"needDesc":format!("121x{price}"),"maxBuyTimes":max})).collect();
    ticket.extend(dragon_resources());
    let mut resource:Vec<Value>=[(20001,100,5,100),(21001,100,5,100),(61001,100,10,100),(354,10,10,100),(39,10,20,100)].into_iter().enumerate().map(|(i,(id,count,price,max))|json!({"id":90101+i,"getDesc":format!("{id}x{count}"),"needDesc":format!("124x{price}"),"maxBuyTimes":max})).collect();
    resource.extend([
        json!({"id":90150,"getDesc":"2x1000","needDesc":"125x1,145x1,151x1","maxBuyTimes":25}),
        json!({"id":90151,"getDesc":"1x1000","needDesc":"157x1","maxBuyTimes":25}),
        json!({"id":90152,"getDesc":"2x1000","needDesc":"1x2500","maxBuyTimes":100}),
    ]);
    let mut result = Map::new();
    for (name, mut cfg) in [
        (
            "exchange2",
            json!({"list":[{"id":1,"getDesc":"120x1","needDesc":"119x5","maxBuyTimes":1}]}),
        ),
        (
            "privateTicketExchange",
            json!({"name":"Đổi vé quay","limitPeriod":"weekly","list":ticket}),
        ),
        (
            "privateResourceExchange",
            json!({"name":"Đổi tài nguyên","limitPeriod":"weekly","list":resource}),
        ),
    ] {
        if let Some(edit) = edits.get(name) {
            cfg.as_object_mut()
                .ok_or(CatalogError::Invalid)?
                .extend(edit.as_object().ok_or(CatalogError::Invalid)?.clone());
        }
        if name == "privateTicketExchange" {
            let rows = cfg["list"].as_array_mut().ok_or(CatalogError::Invalid)?;
            let ids: std::collections::HashSet<i64> = rows
                .iter()
                .map(|r| r["id"].as_i64().ok_or(CatalogError::Invalid))
                .collect::<Result<_, _>>()?;
            rows.extend(
                dragon_resources()
                    .into_iter()
                    .filter(|row| !ids.contains(&row["id"].as_i64().unwrap())),
            );
        }
        result.insert(name.into(), cfg);
    }
    Ok(Value::Object(result))
}

pub fn load(tx: &Transaction<'_>) -> Result<Value, CatalogError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key='economy:exchanges'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| CatalogError::Database)?;
    let edits: Value = match raw {
        Some(raw) => serde_json::from_str(&raw).map_err(|_| CatalogError::Json)?,
        None => json!({}),
    };
    resolve(&edits)
}

/// Rebuild the exchange2 UI from resolved catalogs and the player's saved limits.
/// Other commerce panels and catalog sources are deliberately outside this adapter.
pub fn refresh(player: &mut Value, configs: &Value, now: i64) -> Result<(), CatalogError> {
    use chrono::{Datelike, Duration, TimeZone, Utc};
    use std::collections::HashMap;
    let mut p = player.clone();
    let day = p["privateDay"]
        .as_str()
        .ok_or(CatalogError::Invalid)?
        .to_owned();
    if p.get("privateCommerce").is_none() {
        p["privateCommerce"] = json!({});
    }
    let commerce = p["privateCommerce"]
        .as_object_mut()
        .ok_or(CatalogError::Invalid)?;
    if commerce.get("day").and_then(Value::as_str) != Some(&day) {
        commerce.insert("day".into(), json!(day));
        commerce.insert("counts".into(), json!({}));
    }
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(CatalogError::Invalid)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(CatalogError::Invalid)?;
    let date = local.date_naive();
    let monday = date
        .checked_sub_signed(Duration::days(local.weekday().num_days_from_monday() as i64))
        .ok_or(CatalogError::Invalid)?
        .format("%Y-%m-%d")
        .to_string();
    let day_start = now
        .checked_add(25_200_000)
        .ok_or(CatalogError::Invalid)?
        .div_euclid(86_400_000)
        .checked_mul(86_400_000)
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(CatalogError::Invalid)?;
    let week_start = day_start
        .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
        .ok_or(CatalogError::Invalid)?;
    let mut prepared = HashMap::new();
    for name in [
        "exchange2",
        "privateTicketExchange",
        "privateResourceExchange",
    ] {
        let cfg = &configs[name];
        let mut value = cfg.clone();
        let period = cfg["limitPeriod"].as_str().unwrap_or("daily");
        let mut start = if period == "weekly" && cfg.get("start").is_none() {
            week_start
        } else {
            day_start
        };
        let mut end = start
            .checked_add(if period == "weekly" && cfg.get("start").is_none() {
                7 * 86_400_000
            } else {
                86_400_000
            })
            .ok_or(CatalogError::Invalid)?;
        let mut window = cfg.clone();
        let window_obj = window.as_object_mut().ok_or(CatalogError::Invalid)?;
        window_obj.entry("start").or_insert(json!(0));
        window_obj.entry("end").or_insert(json!(4_102_444_800i64));
        let active =
            crate::activity_config::is_open(&window, now).map_err(|_| CatalogError::Invalid)?;
        let initial = window["start"].as_i64().ok_or(CatalogError::Invalid)?;
        let interval = match window["repeat"].as_str().unwrap_or("none") {
            "daily" => 86_400,
            "weekly" => 604_800,
            "none" => 0,
            _ => return Err(CatalogError::Invalid),
        };
        let offset = if interval == 0 {
            0
        } else {
            now.div_euclid(1000)
                .checked_sub(initial)
                .ok_or(CatalogError::Invalid)?
                .div_euclid(interval)
                .max(0)
                .checked_mul(interval)
                .ok_or(CatalogError::Invalid)?
        };
        let cycle = initial.checked_add(offset).ok_or(CatalogError::Invalid)?;
        if cfg.get("start").is_some() {
            start = cycle.checked_mul(1000).ok_or(CatalogError::Invalid)?;
            end = window["end"]
                .as_i64()
                .and_then(|v| v.checked_add(offset))
                .and_then(|v| v.checked_mul(1000))
                .ok_or(CatalogError::Invalid)?;
            let until = window
                .get("until")
                .map_or(Some(0), Value::as_i64)
                .ok_or(CatalogError::Invalid)?;
            if until != 0 {
                end = end.min(until.checked_mul(1000).ok_or(CatalogError::Invalid)?);
            }
        }
        if !active {
            start = 0;
            end = 1;
        }
        let rows = value["list"].as_array_mut().ok_or(CatalogError::Invalid)?;
        for row in rows {
            let id = row["id"].as_i64().ok_or(CatalogError::Invalid)?;
            let (bucket, key) = match period {
                "daily" => (
                    commerce
                        .get_mut("counts")
                        .and_then(Value::as_object_mut)
                        .ok_or(CatalogError::Invalid)?,
                    format!("{name}:{id}"),
                ),
                "weekly" => {
                    let weeks = commerce
                        .entry("weeklyCounts")
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                        .ok_or(CatalogError::Invalid)?;
                    (
                        weeks
                            .entry(monday.clone())
                            .or_insert_with(|| json!({}))
                            .as_object_mut()
                            .ok_or(CatalogError::Invalid)?,
                        format!("{name}:{id}"),
                    )
                }
                "event" => {
                    let scope = if let Some(banner) =
                        cfg["privateBannerId"].as_str().filter(|v| !v.is_empty())
                    {
                        format!("{name}:banner:{banner}")
                    } else {
                        format!("{name}:{cycle}")
                    };
                    let events = commerce
                        .entry("eventCounts")
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                        .ok_or(CatalogError::Invalid)?;
                    (
                        events
                            .entry(scope)
                            .or_insert_with(|| json!({}))
                            .as_object_mut()
                            .ok_or(CatalogError::Invalid)?,
                        id.to_string(),
                    )
                }
                _ => return Err(CatalogError::Invalid),
            };
            row["buyTimes"] = json!(bucket
                .get(&key)
                .map_or(Some(0), Value::as_i64)
                .ok_or(CatalogError::Invalid)?);
        }
        let obj = value.as_object_mut().ok_or(CatalogError::Invalid)?;
        obj.insert("start_time".into(), json!(start));
        obj.insert("end_time".into(), json!(end));
        obj.entry("name").or_insert(json!(name));
        obj.entry("desc")
            .or_insert(json!("Vật phẩm đổi trong server riêng"));
        obj.entry("resId").or_insert(json!(126));
        obj.entry("priority").or_insert(json!(300));
        prepared.insert(name, (value, active));
    }
    let (mut target, _) = prepared.remove("exchange2").ok_or(CatalogError::Invalid)?;
    for name in ["privateTicketExchange", "privateResourceExchange"] {
        let (value, active) = prepared.remove(name).ok_or(CatalogError::Invalid)?;
        if active {
            let rows = value["list"]
                .as_array()
                .ok_or(CatalogError::Invalid)?
                .clone();
            target["list"]
                .as_array_mut()
                .ok_or(CatalogError::Invalid)?
                .extend(rows);
            target["start_time"] = value["start_time"].clone();
            target["end_time"] = value["end_time"].clone();
        }
    }
    p["activity"]
        .as_object_mut()
        .ok_or(CatalogError::Invalid)?
        .insert("exchange2".into(), target);
    *player = p;
    Ok(())
}

/// Execute the exchange2 shop using only server-owned catalog rows.
pub fn buy(
    tx: &Transaction<'_>,
    rewards: &crate::rewards::Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, crate::storage::WriteError> {
    use crate::storage::WriteError;
    let id = args
        .get("id")
        .and_then(Value::as_i64)
        .filter(|v| (1..=1_000_000_000).contains(v))
        .ok_or(WriteError::Rejected)?;
    let name = if (90001..=90100).contains(&id) {
        "privateTicketExchange"
    } else if (90101..=90200).contains(&id) {
        "privateResourceExchange"
    } else {
        "exchange2"
    };
    let configs = load(tx).map_err(|_| WriteError::Rejected)?;
    let counts = crate::exchange_core::buy(rewards, player, name, &configs[name], id, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh(player, &configs, now).map_err(|_| WriteError::Rejected)?;
    let offers = crate::goods_catalog::load(tx, now).map_err(|_| WriteError::Rejected)?;
    crate::goods_catalog::refresh(player, &offers, now).map_err(|_| WriteError::Rejected)?;
    crate::offer_catalog::refresh_all(tx, player, rewards, now)?;
    let player_id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_exchange',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":player_id,"route":"logic.playerHandler.exchange2Buy","id":id})
                .to_string()
        ],
    )?;
    Ok(counts)
}
