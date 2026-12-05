//! Base private goods and card catalog; SP and other offer shops remain separate.
use chrono::{Datelike, Duration, TimeZone, Utc};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
use std::str::FromStr;

#[derive(Debug)]
pub enum GoodsCatalogError {
    Invalid,
    Database,
    Overflow,
}

pub fn resolve(edits: &Value, dream: &Value, now: i64) -> Result<Value, GoodsCatalogError> {
    let edits = edits.as_object().ok_or(GoodsCatalogError::Invalid)?;
    let mut defaults = Map::new();
    for (id, name, cost, point, rewards, limit) in [
        (1, "Vé thường ×1", 300, 3, "119x1,2x1", 1),
        (2, "Vé cao cấp ×1", 600, 6, "120x1,2x1", 1),
        (3, "Nước luyện tập ×20", 200, 2, "20001x20", 5),
        (4, "Vé vòng quay ×1", 100, 1, "88x1", 8),
        (5, "Xúc xắc thường ×1", 50, 1, "94x1", 20),
        (6, "Xúc xắc vàng ×1", 100, 2, "95x1", 5),
        (901, "Thẻ Gem riêng · 7 ngày", 175, 175, "102x1", 1),
        (902, "Thẻ Gem riêng · 30 ngày", 1500, 1500, "102x1", 1),
        (903, "Thẻ Gem riêng · 30 ngày", 3000, 3000, "102x1", 1),
        (904, "Thẻ Gem riêng · 365 ngày", 54750, 54750, "102x1", 1),
    ] {
        let key = id.to_string();
        let mut row =
            json!({"name":name,"cost":cost,"point":point,"rewards":rewards,"limit":limit});
        if let Some(edit) = edits.get(&key) {
            row.as_object_mut()
                .ok_or(GoodsCatalogError::Invalid)?
                .extend(edit.as_object().ok_or(GoodsCatalogError::Invalid)?.clone());
        }
        defaults.insert(key, row);
    }
    if dream["options"]["linkDiceShop"] == true {
        let open =
            crate::activity_config::is_open(dream, now).map_err(|_| GoodsCatalogError::Invalid)?;
        let (start, end) = if let Some(start) = dream.get("start") {
            let start = start.as_i64().ok_or(GoodsCatalogError::Invalid)?;
            let end = dream["end"].as_i64().ok_or(GoodsCatalogError::Invalid)?;
            let step = match dream["repeat"].as_str().unwrap_or("none") {
                "daily" => 86_400,
                "weekly" => 604_800,
                "none" => 0,
                _ => return Err(GoodsCatalogError::Invalid),
            };
            let offset = if step == 0 {
                0
            } else {
                now.div_euclid(1000)
                    .checked_sub(start)
                    .ok_or(GoodsCatalogError::Overflow)?
                    .div_euclid(step)
                    .max(0)
                    .checked_mul(step)
                    .ok_or(GoodsCatalogError::Overflow)?
            };
            let a = start
                .checked_add(offset)
                .ok_or(GoodsCatalogError::Overflow)?;
            let mut b = end.checked_add(offset).ok_or(GoodsCatalogError::Overflow)?;
            let until = dream
                .get("until")
                .map_or(Some(0), Value::as_i64)
                .ok_or(GoodsCatalogError::Invalid)?;
            if until != 0 {
                b = b.min(until)
            };
            (a, b)
        } else {
            let local = Utc
                .timestamp_millis_opt(now)
                .single()
                .ok_or(GoodsCatalogError::Invalid)?
                .checked_add_signed(Duration::hours(7))
                .ok_or(GoodsCatalogError::Overflow)?;
            let day = now
                .checked_add(25_200_000)
                .ok_or(GoodsCatalogError::Overflow)?
                .div_euclid(86_400_000)
                .checked_mul(86_400)
                .and_then(|v| v.checked_sub(25_200))
                .ok_or(GoodsCatalogError::Overflow)?;
            let start = day
                .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400)
                .ok_or(GoodsCatalogError::Overflow)?;
            (
                start,
                start
                    .checked_add(604_800)
                    .ok_or(GoodsCatalogError::Overflow)?,
            )
        };
        for key in ["5", "6"] {
            let row = defaults
                .get_mut(key)
                .and_then(Value::as_object_mut)
                .ok_or(GoodsCatalogError::Invalid)?;
            let enabled = row.get("enabled").map_or(true, |v| v == true) && open;
            row.extend(Map::from_iter([
                ("start".into(), json!(start)),
                ("end".into(), json!(end)),
                ("repeat".into(), json!("none")),
                ("until".into(), json!(0)),
                ("enabled".into(), json!(enabled)),
                ("privateDreamShop".into(), json!(true)),
            ]));
        }
    }
    Ok(Value::Object(defaults))
}

pub fn load(tx: &Transaction<'_>, now: i64) -> Result<Value, GoodsCatalogError> {
    let get = |key: &str| -> Result<Value, GoodsCatalogError> {
        let raw: Option<String> = tx
            .query_row("SELECT data FROM ops_records WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|_| GoodsCatalogError::Database)?;
        match raw {
            Some(v) => serde_json::from_str(&v).map_err(|_| GoodsCatalogError::Invalid),
            None => Ok(json!({})),
        }
    };
    resolve(&get("economy:goods")?, &get("activity:dream")?, now)
}

pub fn refresh(player: &mut Value, offers: &Value, now: i64) -> Result<(), GoodsCatalogError> {
    let mut p = player.clone();
    let day = p["privateDay"]
        .as_str()
        .ok_or(GoodsCatalogError::Invalid)?
        .to_owned();
    if p.get("privateCommerce").is_none() {
        p["privateCommerce"] = json!({});
    }
    let commerce = p["privateCommerce"]
        .as_object_mut()
        .ok_or(GoodsCatalogError::Invalid)?;
    if commerce.get("day").and_then(Value::as_str) != Some(&day) {
        commerce.insert("day".into(), json!(day));
        commerce.insert("counts".into(), json!({}));
    }
    let counters = commerce
        .get("counts")
        .and_then(Value::as_object)
        .ok_or(GoodsCatalogError::Invalid)?
        .clone();
    for field in [
        "weekCardExpire",
        "monthCardExpire",
        "bigMonthCardExpire",
        "yearCardExpire",
    ] {
        if p.get(field).is_none() {
            p[field] = json!(0);
        }
    }
    if p.get("buyGoodsTimesMap").is_none() {
        p["buyGoodsTimesMap"] = json!({});
    }
    let existing = p["extra"]["goodsList"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut goods = existing.clone();
    for (key, row) in offers.as_object().ok_or(GoodsCatalogError::Invalid)? {
        if existing
            .get(key)
            .is_some_and(|r| r.get("spBannerId").is_some() || r.get("privateOfferShopId").is_some())
        {
            continue;
        }
        let id = key.parse::<i64>().map_err(|_| GoodsCatalogError::Invalid)?;
        let mut window = row.clone();
        let w = window.as_object_mut().ok_or(GoodsCatalogError::Invalid)?;
        w.entry("start").or_insert(json!(0));
        w.entry("end").or_insert(json!(4_102_444_800i64));
        let active = crate::activity_config::is_open(&window, now)
            .map_err(|_| GoodsCatalogError::Invalid)?;
        if !active && !(901..=904).contains(&id) {
            goods.shift_remove(key);
            continue;
        }
        let used = counters
            .get(&format!("goods:{id}"))
            .map_or(Some(0), Value::as_i64)
            .ok_or(GoodsCatalogError::Invalid)?;
        let cost = row["cost"].as_i64().ok_or(GoodsCatalogError::Invalid)?;
        let point = row["point"].as_i64().ok_or(GoodsCatalogError::Invalid)?;
        let limit = row["limit"].as_i64().ok_or(GoodsCatalogError::Invalid)?;
        let gem = row.get("allowGem").map_or(true, |v| v == true);
        let show = if gem {
            format!("{cost} Gem")
        } else {
            format!("{point} vé")
        };
        let desc = if active {
            format!(
                "{} trong game. Còn lại hôm nay: {}",
                if gem {
                    "Đổi bằng gem/phiếu"
                } else {
                    "Chỉ đổi bằng phiếu"
                },
                (limit - used).max(0)
            )
        } else {
            "Gói đang đóng hoặc ngoài thời gian chạy".into()
        };
        let mut value = json!({"id":id,"name":row["name"],"price":cost,"privateCostGem":if gem{cost}else{0},"needPoint":point,"imgId":id,"show":show,"gem":0,"gift":0,"firstGiftRate":0,"isFirstDouble":false,"priceRate":1,"isRecommend":false,"isMonthCard":false,"isBigMonthCard":false,"isYearCard":false,"isWeekCard":false,"dailyGem":0,"point":false,"privateEnabled":active,"desc":desc});
        if let Some((flag, daily)) = match id {
            901 => Some(("isWeekCard", 25)),
            902 => Some(("isMonthCard", 50)),
            903 => Some(("isBigMonthCard", 100)),
            904 => Some(("isYearCard", 150)),
            _ => None,
        } {
            value[flag] = json!(1);
            value["gem"] = json!(1);
            value["dailyGem"] = json!(daily);
        }
        goods.insert(key.clone(), value);
    }
    p["extra"]
        .as_object_mut()
        .ok_or(GoodsCatalogError::Invalid)?
        .insert("goodsList".into(), Value::Object(goods));
    let total =
        crate::inventory::stack_count(&p, 2, now).map_err(|_| GoodsCatalogError::Invalid)?;
    p["topUpPoint"] = Value::Number(
        serde_json::Number::from_str(&total.to_string())
            .map_err(|_| GoodsCatalogError::Overflow)?,
    );
    *player = p;
    Ok(())
}

/// Purchase only base goods and cards; special SP and custom offers remain unsupported.
pub fn buy(
    tx: &Transaction<'_>,
    rewards: &crate::rewards::Rewards,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, crate::storage::WriteError> {
    use crate::storage::WriteError;
    let id = match action {
        "buyGemGoods" => args.get("id"),
        "costTopUpPoint" | "costTopUpPoint2" => args.get("goodsId"),
        _ => None,
    }
    .and_then(Value::as_i64)
    .ok_or(WriteError::Rejected)?;
    let key = id.to_string();
    let displayed = &player["extra"]["goodsList"][&key];
    let is_sp = displayed.get("spBannerId").is_some();
    let is_offer = displayed.get("privateOfferShopId").is_some();
    let voucher_cost = if action == "costTopUpPoint" {
        displayed["needPoint"].as_i64().unwrap_or(0)
    } else {
        0
    };
    let counts = if is_sp {
        crate::sp_offers::purchase(tx, player, rewards, action, args, now)?
    } else if is_offer {
        crate::offer_catalog::buy(tx, rewards, player, action, args, now)?
    } else {
        let offers = load(tx, now).map_err(|_| WriteError::Rejected)?;
        let offer = offers.get(&key).ok_or(WriteError::Rejected)?;
        crate::goods_core::buy(rewards, player, action, args, offer, now)
            .map_err(|_| WriteError::Rejected)?
    };
    let exchanges = crate::exchange_catalog::load(tx).map_err(|_| WriteError::Rejected)?;
    crate::exchange_catalog::refresh(player, &exchanges, now).map_err(|_| WriteError::Rejected)?;
    crate::offer_catalog::refresh_all(tx, player, rewards, now)?;
    let player_id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    if voucher_cost > 0 {
        tx.execute("INSERT INTO event_metrics(player,metric,amount,created) VALUES(?1,'voucher_spent',?2,?3)",rusqlite::params![player_id,voucher_cost,now/1000])?;
    }
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_exchange',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":player_id,"route":format!("logic.playerHandler.{action}"),"id":id})
                .to_string()
        ],
    )?;
    Ok(counts)
}
