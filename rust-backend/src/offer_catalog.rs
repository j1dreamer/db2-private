//! Resolve stored shops and the two recruitment-linked default ticket shops.
use chrono::{Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Debug)]
pub enum OfferCatalogError {
    Invalid,
    Overflow,
}

fn preset(ticket: i64, name: &str, base: i64) -> Value {
    let item = |id, count| json!({"entityId":id,"count":count,"extra":{}});
    let mut rows = vec![
        json!({"enabled":true,"currency":"free","price":0,"limit":1,"rewards":[item(102,50)]}),
    ];
    for (limit, count, amount, original, price) in [
        (1, 2, 1280, "1,28 ¥", 128),
        (1, 5, 3280, "3,28 ¥", 328),
        (3, 9, 6480, "6,48 ¥", 648),
        (6, 15, 10000, "10 ¥", 1000),
        (999, 30, 20000, "20 ¥", 2000),
    ] {
        rows.push(json!({"enabled":true,"currency":"voucher","price":price,"limit":limit,"originalPrice":original,"rewards":[item(ticket,count),item(102,amount),item(98,amount)]}));
    }
    for (i, row) in rows.iter_mut().enumerate() {
        row["id"] = json!(base + i as i64);
        row["rotationRewards"] = json!([]);
    }
    json!({"id":format!("auto_{name}"),"kind":"limited","name":if ticket==91{"Quà Hạn Giờ · Black Goku"}else{"Quà Hạn Giờ · Goku Saiyan"},"leftResId":4,"itemResId":2,"rows":rows,"limitPeriod":"daily","cycleHours":0})
}
fn matches(shop: &Value, ticket: i64) -> bool {
    shop["kind"] == "limited"
        && shop["rows"].as_array().is_some_and(|rows| {
            rows.iter().any(|r| {
                r["currency"] != "free"
                    && r["rewards"]
                        .as_array()
                        .is_some_and(|rewards| rewards.iter().any(|v| v["entityId"] == ticket))
            })
        })
}
fn event_window(config: &Value, now: i64) -> Result<Option<(i64, i64)>, OfferCatalogError> {
    if !crate::activity_config::is_open(config, now).map_err(|_| OfferCatalogError::Invalid)? {
        return Ok(None);
    }
    if let Some(start) = config.get("start") {
        let start = start.as_i64().ok_or(OfferCatalogError::Invalid)?;
        let end = config["end"].as_i64().ok_or(OfferCatalogError::Invalid)?;
        let step = match config["repeat"].as_str().unwrap_or("none") {
            "none" => 0,
            "daily" => 86_400,
            "weekly" => 604_800,
            _ => return Err(OfferCatalogError::Invalid),
        };
        let offset = if step == 0 {
            0
        } else {
            now.div_euclid(1000)
                .checked_sub(start)
                .ok_or(OfferCatalogError::Overflow)?
                .div_euclid(step)
                .max(0)
                .checked_mul(step)
                .ok_or(OfferCatalogError::Overflow)?
        };
        let start = start
            .checked_add(offset)
            .ok_or(OfferCatalogError::Overflow)?;
        let mut end = end.checked_add(offset).ok_or(OfferCatalogError::Overflow)?;
        let until = config
            .get("until")
            .map_or(Some(0), Value::as_i64)
            .ok_or(OfferCatalogError::Invalid)?;
        if until != 0 {
            end = end.min(until);
        }
        Ok(Some((start, end)))
    } else {
        let local = Utc
            .timestamp_millis_opt(now)
            .single()
            .ok_or(OfferCatalogError::Invalid)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(OfferCatalogError::Overflow)?;
        let day = now
            .checked_add(25_200_000)
            .ok_or(OfferCatalogError::Overflow)?
            .div_euclid(86_400_000)
            .checked_mul(86_400)
            .and_then(|v| v.checked_sub(25_200))
            .ok_or(OfferCatalogError::Overflow)?;
        let start = day
            .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400)
            .ok_or(OfferCatalogError::Overflow)?;
        Ok(Some((
            start,
            start
                .checked_add(604_800)
                .ok_or(OfferCatalogError::Overflow)?,
        )))
    }
}

pub fn resolve(stored: &Value, events: &Value, now: i64) -> Result<Vec<Value>, OfferCatalogError> {
    let shops = stored.as_array().ok_or(OfferCatalogError::Invalid)?;
    let mut out = Vec::new();
    let mut selected = HashSet::new();
    for (event, ticket, name, base) in [
        ("scorePoint2", 91, "x7_daily_black", 1_499_999_800),
        ("scorePoint3", 92, "x7_daily_saiyan", 1_499_999_810),
    ] {
        let empty = json!({});
        let cfg = events.get(event).unwrap_or(&empty);
        let Some((start, end)) = event_window(cfg, now)? else {
            continue;
        };
        let matching: Vec<&Value> = shops.iter().filter(|s| matches(s, ticket)).collect();
        let mut shop = if let Some(first) = matching.first() {
            for row in &matching {
                selected.insert(
                    row["id"]
                        .as_str()
                        .ok_or(OfferCatalogError::Invalid)?
                        .to_owned(),
                );
            }
            (*first).clone()
        } else {
            preset(ticket, name, base)
        };
        let obj = shop.as_object_mut().ok_or(OfferCatalogError::Invalid)?;
        obj.insert("enabled".into(), json!(true));
        obj.insert("start".into(), json!(start));
        obj.insert("end".into(), json!(end));
        obj.insert("repeat".into(), json!("none"));
        obj.insert("until".into(), json!(0));
        out.push(shop);
    }
    for shop in shops {
        let id = shop["id"].as_str().ok_or(OfferCatalogError::Invalid)?;
        if selected.contains(id) || matches(shop, 91) || matches(shop, 92) {
            continue;
        }
        out.push(shop.clone());
    }
    Ok(out)
}

/// Load shop and recruitment-event settings from the existing SQLite records.
pub fn load(tx: &rusqlite::Transaction<'_>, now: i64) -> Result<Vec<Value>, OfferCatalogError> {
    use rusqlite::OptionalExtension;
    let read = |key: &str| -> Result<Value, OfferCatalogError> {
        let raw: Option<String> = tx
            .query_row("SELECT data FROM ops_records WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|_| OfferCatalogError::Invalid)?;
        match raw {
            Some(raw) => serde_json::from_str(&raw).map_err(|_| OfferCatalogError::Invalid),
            None => Ok(json!({})),
        }
    };
    let cfg = read("economy:offer-shops")?;
    let shops = cfg.get("shops").cloned().unwrap_or_else(|| json!([]));
    let events = json!({"scorePoint2":read("activity:scorePoint2")?,"scorePoint3":read("activity:scorePoint3")?});
    resolve(&shops, &events, now)
}

/// Rebuild the supported offer panels and purchase entries from resolved shops.
pub fn refresh(
    player: &mut Value,
    shops: &[Value],
    rewards: &crate::rewards::Rewards,
    now: i64,
) -> Result<(), OfferCatalogError> {
    let mut copy = player.clone();
    let map = copy["activity"]["map"]
        .as_object_mut()
        .ok_or(OfferCatalogError::Invalid)?;
    map.retain(|key, _| {
        !key.starts_with("privateOfferShop_") && !key.starts_with("topUpMoneyNewRole_")
    });
    let goods = copy["extra"]["goodsList"]
        .as_object_mut()
        .ok_or(OfferCatalogError::Invalid)?;
    goods.retain(|_, v| v.get("privateOfferShopId").is_none());
    for shop in shops {
        if !crate::activity_config::is_open(shop, now).map_err(|_| OfferCatalogError::Invalid)? {
            continue;
        }
        let id = shop["id"].as_str().ok_or(OfferCatalogError::Invalid)?;
        let title = shop["name"].as_str().ok_or(OfferCatalogError::Invalid)?;
        let kind = shop["kind"].as_str().unwrap_or("offer");
        let daily = shop["limitPeriod"] == "daily";
        let mut reach = serde_json::Map::new();
        let mut panel_rows = Vec::new();
        for row in shop["rows"].as_array().ok_or(OfferCatalogError::Invalid)? {
            if row["enabled"] != true {
                continue;
            }
            let row_id = row["id"].as_i64().ok_or(OfferCatalogError::Invalid)?;
            let currency = row["currency"].as_str().ok_or(OfferCatalogError::Invalid)?;
            let limit = row["limit"].as_i64().ok_or(OfferCatalogError::Invalid)?;
            let used = crate::offer_core::used(&copy, shop, row, now)
                .map_err(|_| OfferCatalogError::Invalid)?;
            let counter = format!(
                "{}{row_id}",
                if currency == "free" {
                    "free_"
                } else {
                    "buyGoods_"
                }
            );
            reach.insert(counter.clone(), json!(used));
            let list = crate::offer_core::rewards_for(shop, row, now)
                .map_err(|_| OfferCatalogError::Invalid)?;
            let desc = crate::activity_config::description(&json!(list))
                .map_err(|_| OfferCatalogError::Invalid)?;
            let label = if kind == "newHero" {
                "Còn $2 lượt".to_owned()
            } else {
                format!(
                    "Đã mua {used}/{limit} · Còn {} {}",
                    (limit - used).max(0),
                    if daily { "hôm nay" } else { "trong kỳ" }
                )
            };
            let status = if used >= limit {
                3
            } else if currency == "free" {
                2
            } else {
                1
            };
            panel_rows.push(json!({"dropListDesc":desc,"needMap":{counter:used+1},"status":status,"desc":label,"buyMaxTimes":limit,"buyTimes":used}));
            if currency != "free" {
                let price = row["price"].as_i64().ok_or(OfferCatalogError::Invalid)?;
                let gem = currency == "gem";
                let value = json!({"id":row_id,"name":title,"price":price,"privateCostGem":if gem{price}else{0},"needPoint":if gem{0}else{price},"show":format!("{price} {}",if gem{"Gem"}else{"vé"}),"gem":0,"gift":0,"priceRate":1,"isNoUsePoint":gem,"privateOfferShopId":id,"privateOfferVoucherOnly":!gem,"desc":format!("Giới hạn {limit} {}",if daily{"lượt/ngày"}else{"lượt trong kỳ"})});
                let goods = copy["extra"]["goodsList"]
                    .as_object_mut()
                    .ok_or(OfferCatalogError::Invalid)?;
                let key = row_id.to_string();
                if !goods
                    .get(&key)
                    .is_some_and(|v| v.get("spBannerId").is_some())
                {
                    goods.insert(key, value);
                }
            }
        }
        if panel_rows.is_empty() {
            continue;
        }
        let start = shop["start"].as_i64().ok_or(OfferCatalogError::Invalid)?;
        let mut end = shop["end"].as_i64().ok_or(OfferCatalogError::Invalid)?;
        let until = shop
            .get("until")
            .map_or(Some(0), Value::as_i64)
            .ok_or(OfferCatalogError::Invalid)?;
        if until != 0 {
            end = end.min(until);
        }
        if shop["limitPeriod"] == "event" {
            let hours = shop
                .get("cycleHours")
                .map_or(Some(0), Value::as_i64)
                .ok_or(OfferCatalogError::Invalid)?;
            if hours != 0 {
                end = end.min(
                    crate::offer_core::period(shop, now)
                        .map_err(|_| OfferCatalogError::Invalid)?
                        .checked_add(hours.checked_mul(3600).ok_or(OfferCatalogError::Overflow)?)
                        .ok_or(OfferCatalogError::Overflow)?,
                );
            }
        }
        let mut panel = if kind == "newHero" {
            let hero =
                crate::offer_core::hero_id(shop, now).map_err(|_| OfferCatalogError::Invalid)?;
            let class = rewards
                .entities
                .get(hero)
                .map_err(|_| OfferCatalogError::Invalid)?["classId"]
                .as_i64()
                .ok_or(OfferCatalogError::Invalid)?;
            let tomorrow = now
                .checked_add(25_200_000)
                .ok_or(OfferCatalogError::Overflow)?
                .div_euclid(86_400_000)
                .checked_add(1)
                .and_then(|v| v.checked_mul(86_400))
                .and_then(|v| v.checked_sub(25_200))
                .ok_or(OfferCatalogError::Overflow)?;
            end = end.min(tomorrow);
            json!({"name":format!("topUpMoneyNewRole_{id}"),"type":"buyGoods","desc":title,"resId":126,"priority":300,"classId":class})
        } else {
            json!({"name":format!("privateOfferShop_{id}"),"type":"buyGoods","desc":title,"resId":if kind=="limited"{109}else{135},"priority":300,"leftResId":shop.get("leftResId").cloned().unwrap_or(json!(4)),"itemResId":shop.get("itemResId").cloned().unwrap_or(json!(2))})
        };
        panel["start_time"] = json!(start.checked_mul(1000).ok_or(OfferCatalogError::Overflow)?);
        panel["end_time"] = json!(end.checked_mul(1000).ok_or(OfferCatalogError::Overflow)?);
        panel["reachMap"] = json!(reach);
        panel["rewards"] = json!(panel_rows);
        let key = panel["name"]
            .as_str()
            .ok_or(OfferCatalogError::Invalid)?
            .to_owned();
        copy["activity"]["map"]
            .as_object_mut()
            .ok_or(OfferCatalogError::Invalid)?
            .insert(key, panel);
    }
    *player = copy;
    Ok(())
}

/// Refresh supported base activities and resolved offer shops together.
pub fn refresh_all(
    tx: &rusqlite::Transaction<'_>,
    player: &mut Value,
    rewards: &crate::rewards::Rewards,
    now: i64,
) -> Result<(), crate::storage::WriteError> {
    use crate::storage::WriteError;
    let offers = crate::goods_catalog::load(tx, now).map_err(|_| WriteError::Rejected)?;
    crate::goods_catalog::refresh(player, &offers, now).map_err(|_| WriteError::Rejected)?;
    let exchange = crate::exchange4::load_named(tx, "exchange")?;
    crate::exchange4::refresh_named(player, &exchange, "exchange", now)?;
    for name in ["privateGuild", "privateRuins"] {
        let cfg = if name == "privateRuins" {
            crate::exchange4::load_named_with_entities(tx, name, now, &rewards.entities)?
        } else {
            crate::exchange4::load_named_at(tx, name, now)?
        };
        crate::exchange4::refresh_named(player, &cfg, name, now)?;
    }
    let exchange4 = crate::exchange4::load(tx)?;
    crate::exchange4::refresh(player, &exchange4, now)?;
    crate::activity_task_claim::refresh(tx, player, now)?;
    crate::activity_wheel::refresh(tx, player, now)?;
    crate::sp_banner::refresh(tx, player, &rewards.entities, now)?;
    let sp_exchange = crate::sp_exchange::load(tx, now)?;
    crate::sp_exchange::refresh(player, &sp_exchange, now)?;
    crate::dream_board::refresh(tx, player, rewards, &offers, now)?;
    crate::star_score::refresh(tx, player, now)?;
    crate::custom_events::refresh(tx, player, now)?;
    crate::activity_icons::refresh(tx, player, now)?;
    let shops = load(tx, now).map_err(|_| WriteError::Rejected)?;
    refresh(player, &shops, rewards, now).map_err(|_| WriteError::Rejected)
}

pub fn buy(
    tx: &rusqlite::Transaction<'_>,
    rewards: &crate::rewards::Rewards,
    player: &mut Value,
    action: &str,
    args: &serde_json::Map<String, Value>,
    now: i64,
) -> Result<Value, crate::storage::WriteError> {
    use crate::storage::WriteError;
    let id = match action {
        "buyGemGoods" => args.get("id"),
        "costTopUpPoint" => args.get("goodsId"),
        _ => None,
    }
    .and_then(Value::as_i64)
    .ok_or(WriteError::Rejected)?;
    let shops = load(tx, now).map_err(|_| WriteError::Rejected)?;
    let shop = shops
        .iter()
        .find(|s| {
            s["rows"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["id"].as_i64() == Some(id)))
        })
        .ok_or(WriteError::Rejected)?;
    crate::offer_core::buy(rewards, player, shop, action, args, now)
        .map_err(|_| WriteError::Rejected)
}
