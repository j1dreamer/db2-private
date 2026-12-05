//! Restricted activity reward claims: activity points, weekly login, recurring rewards.
use crate::{
    activity_config, activity_daily, activity_dream_card, activity_login, activity_repeat,
    activity_save_select, activity_vip, drops, rewards::Rewards, storage::WriteError,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

fn config(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(raw) => Ok(serde_json::from_str(&raw)?),
        None => Ok(json!({})),
    }
}

pub fn control(
    tx: &Transaction<'_>,
    player: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<(), WriteError> {
    let target = match action {
        "activitySaveGem" => "saveGemUpgradeLevel",
        "activitySelectDropList" => "privateSelect",
        "updateFreeActivity" => "saveGemUpgradeLevelFree",
        "fillTaskActive" => "task_active",
        "fillLoginTopUp" => "privateLogin",
        _ => return Err(WriteError::Rejected),
    };
    if args.get("activityName").and_then(Value::as_str) != Some(target)
        || !activity_config::is_open(&config(tx, target)?, now).map_err(|_| WriteError::Rejected)?
    {
        return Err(WriteError::Rejected);
    }
    match action {
        "activitySaveGem" => {
            if player["privateActivities"]["saved"].as_i64().unwrap_or(0) != 0 {
                return Err(WriteError::Rejected);
            }
            crate::inventory::consume(player, 102, 1000, now).map_err(|_| WriteError::Rejected)?;
            player["privateActivities"]["saved"] = json!(1000);
        }
        "activitySelectDropList" => {
            let choices = args
                .get("selectDropIdxs")
                .and_then(Value::as_array)
                .filter(|v| v.len() == 1)
                .ok_or(WriteError::Rejected)?;
            let index = choices[0]
                .as_u64()
                .filter(|v| *v < 3)
                .ok_or(WriteError::Rejected)?;
            if !player["privateActivities"]["selected"].is_null() {
                return Err(WriteError::Rejected);
            }
            player["privateActivities"]["selected"] = json!(index);
        }
        "fillTaskActive" => {
            let cost = args
                .get("oneCostGem")
                .map_or(Some(2), Value::as_i64)
                .ok_or(WriteError::Rejected)?;
            if cost != 2 {
                return Err(WriteError::Rejected);
            }
            let current = player["task"]["dailyActivePoint"]
                .as_i64()
                .ok_or(WriteError::Rejected)?;
            let filled = player["privateActivities"]["daily"]["filled"]
                .as_i64()
                .ok_or(WriteError::Rejected)?;
            let missing = 100i64
                .checked_sub(current)
                .and_then(|v| v.checked_sub(filled))
                .ok_or(WriteError::Rejected)?
                .max(0);
            if missing > 0 {
                crate::inventory::consume(
                    player,
                    102,
                    missing.checked_mul(2).ok_or(WriteError::Rejected)?,
                    now,
                )
                .map_err(|_| WriteError::Rejected)?;
                player["privateActivities"]["daily"]["filled"] =
                    json!(filled.checked_add(missing).ok_or(WriteError::Rejected)?);
            }
        }
        "fillLoginTopUp" => {
            use chrono::{Datelike, TimeZone, Utc};
            let local = Utc
                .timestamp_millis_opt(now)
                .single()
                .ok_or(WriteError::Rejected)?
                .checked_add_signed(chrono::Duration::hours(7))
                .ok_or(WriteError::Rejected)?;
            let day_start = now
                .checked_add(25_200_000)
                .ok_or(WriteError::Rejected)?
                .div_euclid(86_400_000)
                .checked_mul(86_400_000)
                .and_then(|v| v.checked_sub(25_200_000))
                .ok_or(WriteError::Rejected)?;
            let week_end = day_start
                .checked_add((7 - local.weekday().num_days_from_monday() as i64) * 86_400_000)
                .ok_or(WriteError::Rejected)?;
            if week_end.checked_sub(now).ok_or(WriteError::Rejected)? > 2 * 86_400_000 {
                return Err(WriteError::Rejected);
            }
            let weekly = &player["privateActivities"]["weekly"];
            let days = weekly["loginDays"]
                .as_array()
                .ok_or(WriteError::Rejected)?
                .len() as i64;
            let filled = weekly["filled"].as_i64().ok_or(WriteError::Rejected)?;
            let missing = 7i64
                .checked_sub(days)
                .and_then(|v| v.checked_sub(filled))
                .ok_or(WriteError::Rejected)?
                .max(0);
            if missing > 0 {
                crate::inventory::consume(
                    player,
                    102,
                    missing.checked_mul(50).ok_or(WriteError::Rejected)?,
                    now,
                )
                .map_err(|_| WriteError::Rejected)?;
                player["privateActivities"]["weekly"]["filled"] =
                    json!(filled.checked_add(missing).ok_or(WriteError::Rejected)?);
            }
        }
        _ => {}
    }
    refresh(tx, player, now)?;
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    let route = format!("logic.playerHandler.{action}");
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",
        params![
            now / 1000,
            json!({"player":id,"route":route,"args":args,"rewards":[]}).to_string()
        ],
    )?;
    Ok(())
}

/// Build the base panel and apply its persisted settings within the same snapshot.
pub fn refresh(tx: &Transaction<'_>, player: &mut Value, now: i64) -> Result<(), WriteError> {
    let dream = config(tx, "dream")?;
    let cycle = if let Some(start) = dream.get("start") {
        let start = start.as_i64().ok_or(WriteError::Rejected)?;
        let step = match dream["repeat"].as_str().unwrap_or("none") {
            "daily" => 86_400,
            "weekly" => 604_800,
            "none" => 0,
            _ => return Err(WriteError::Rejected),
        };
        let offset = if step == 0 {
            0
        } else {
            now.div_euclid(1000)
                .checked_sub(start)
                .ok_or(WriteError::Rejected)?
                .div_euclid(step)
                .max(0)
                .checked_mul(step)
                .ok_or(WriteError::Rejected)?
        };
        Some(start.checked_add(offset).ok_or(WriteError::Rejected)?)
    } else {
        None
    };
    activity_daily::refresh(player, now, cycle).map_err(|_| WriteError::Rejected)?;
    activity_config::apply_task_active(player, &config(tx, "task_active")?, now)
        .map_err(|_| WriteError::Rejected)?;
    activity_login::refresh(player, now).map_err(|_| WriteError::Rejected)?;
    activity_config::apply_login(player, &config(tx, "privateLogin")?, now)
        .map_err(|_| WriteError::Rejected)?;
    if player["activity"]["map"]["privateLogin"]["start_time"] == 0
        && player["activity"]["map"]["privateLogin"]["end_time"] == 1
    {
        player["activity"]["map"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .shift_remove("privateLogin");
    }
    activity_save_select::refresh(player, now).map_err(|_| WriteError::Rejected)?;
    for name in [
        "saveGemUpgradeLevel",
        "saveGemUpgradeLevelFree",
        "privateSelect",
    ] {
        activity_config::apply_save(player, &config(tx, name)?, now, name)
            .map_err(|_| WriteError::Rejected)?;
    }
    activity_vip::refresh(player).map_err(|_| WriteError::Rejected)?;
    activity_config::apply_vip(player, &config(tx, "upgradeVip")?, now)
        .map_err(|_| WriteError::Rejected)?;
    activity_dream_card::refresh(player, now).map_err(|_| WriteError::Rejected)?;
    let dream_cfg = config(tx, "dream")?;
    let quest_cfg = config(tx, "dreamRollQuest")?;
    activity_config::apply_dream_quest(player, &quest_cfg, now)
        .map_err(|_| WriteError::Rejected)?;
    if !activity_config::is_open(&dream_cfg, now).map_err(|_| WriteError::Rejected)?
        || !activity_config::is_open(&quest_cfg, now).map_err(|_| WriteError::Rejected)?
    {
        player["activity"]["map"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .shift_remove("dreamRollQuest");
    }
    activity_config::apply_card(player, &config(tx, "buyCard7day")?, now)
        .map_err(|_| WriteError::Rejected)?;
    for (i, id) in [902, 903, 904, 901].into_iter().enumerate() {
        let key = id.to_string();
        if player["extra"]["goodsList"]
            .get(&key)
            .is_some_and(|v| v.is_object() && !v.as_object().unwrap().is_empty())
        {
            let desc =
                player["activity"]["map"]["buyCard7day"]["rewards"][i]["dropListDesc"].clone();
            let mut amount = 0i64;
            for item in drops::description(&desc).map_err(|_| WriteError::Rejected)? {
                if item["entityId"] == 102 {
                    amount = amount
                        .checked_add(item["count"].as_i64().ok_or(WriteError::Rejected)?)
                        .ok_or(WriteError::Rejected)?;
                }
            }
            player["extra"]["goodsList"][&key]["dailyGem"] = json!(amount);
        }
    }
    activity_repeat::refresh(player, now).map_err(|_| WriteError::Rejected)?;
    activity_config::apply_repeat(player, &config(tx, "endless_reward")?, now)
        .map_err(|_| WriteError::Rejected)
}

pub fn claim(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let names = args
        .get("activityNames")
        .and_then(Value::as_array)
        .ok_or(WriteError::Rejected)?;
    let indices = args
        .get("rewardIdxs")
        .and_then(Value::as_array)
        .ok_or(WriteError::Rejected)?;
    if names.is_empty() || names.len() > 50 || names.len() != indices.len() {
        return Err(WriteError::Rejected);
    }
    if names.iter().all(|name| {
        name.as_str().is_some_and(|n| {
            n.starts_with("privateOfferShop_") || n.starts_with("topUpMoneyNewRole_")
        })
    }) {
        let shops = crate::offer_catalog::load(tx, now).map_err(|_| WriteError::Rejected)?;
        let mut unique = HashSet::new();
        let mut totals = Map::new();
        let mut events = Vec::new();
        for (name, index) in names.iter().zip(indices) {
            let name = name.as_str().ok_or(WriteError::Rejected)?;
            let index = match index {
                Value::Number(n) => n.as_u64(),
                Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                    s.parse().ok()
                }
                _ => None,
            }
            .filter(|v| *v <= 1000)
            .ok_or(WriteError::Rejected)?;
            if !unique.insert((name.to_owned(), index)) {
                return Err(WriteError::Rejected);
            }
            let shop = shops
                .iter()
                .find(|shop| {
                    let prefix = if shop["kind"] == "newHero" {
                        "topUpMoneyNewRole_"
                    } else {
                        "privateOfferShop_"
                    };
                    shop["id"]
                        .as_str()
                        .is_some_and(|id| format!("{prefix}{id}") == name)
                })
                .ok_or(WriteError::Rejected)?;
            let received =
                crate::offer_core::claim_free(rewards, player, shop, index as usize, now)
                    .map_err(|_| WriteError::Rejected)?;
            for (key, value) in received.as_object().ok_or(WriteError::Rejected)? {
                let old = totals
                    .get(key)
                    .map_or(Some(0), Value::as_i64)
                    .ok_or(WriteError::Rejected)?;
                totals.insert(
                    key.clone(),
                    json!(old
                        .checked_add(value.as_i64().ok_or(WriteError::Rejected)?)
                        .ok_or(WriteError::Rejected)?),
                );
            }
            events.push(json!([name, index]));
        }
        crate::offer_catalog::refresh_all(tx, player, rewards, now)?;
        let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,'claim_events',?2)",
            params![
                now / 1000,
                json!({"player":id,"events":events,"rewards":totals}).to_string()
            ],
        )?;
        return Ok(Value::Object(totals));
    }
    let mut selected = Vec::new();
    let mut unique = HashSet::new();
    let mut entries = Vec::new();
    let day = player["privateActivities"]["daily"]["day"]
        .as_str()
        .ok_or(WriteError::Rejected)?
        .to_owned();
    for (name, index) in names.iter().zip(indices) {
        let name = name
            .as_str()
            .filter(|n| {
                matches!(
                    *n,
                    "task_active"
                        | "privateLogin"
                        | "upgradeVip"
                        | "dreamRollQuest"
                        | "buyCard7day"
                        | "endless_reward"
                        | "saveGemUpgradeLevel"
                        | "saveGemUpgradeLevelFree"
                        | "privateSelect"
                )
            })
            .ok_or(WriteError::Rejected)?;
        let index = match index {
            Value::Number(n) => n.as_u64(),
            Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                s.parse().ok()
            }
            _ => None,
        }
        .filter(|v| *v <= 1000)
        .ok_or(WriteError::Rejected)?;
        if !unique.insert((name.to_owned(), index)) {
            return Err(WriteError::Rejected);
        }
        let panel = &player["activity"]["map"][name];
        let start = panel["start_time"].as_i64().ok_or(WriteError::Rejected)?;
        let end = panel["end_time"].as_i64().ok_or(WriteError::Rejected)?;
        if (start != -1 || end != -1) && (now < start || now >= end) {
            return Err(WriteError::Rejected);
        }
        let row = panel["rewards"]
            .as_array()
            .and_then(|rows| rows.get(index as usize))
            .ok_or(WriteError::Rejected)?;
        if row["status"] != 2 {
            return Err(WriteError::Rejected);
        }
        entries.extend(drops::description(&row["dropListDesc"]).map_err(|_| WriteError::Rejected)?);
        let period = if name != "endless_reward" {
            panel["privateClaimPeriod"]
                .as_str()
                .ok_or(WriteError::Rejected)?
                .to_owned()
        } else {
            let key = index.to_string();
            let previous = player["privateActivities"]["daily"]["repeat"]
                .get(&key)
                .map_or(Some(0), Value::as_i64)
                .ok_or(WriteError::Rejected)?;
            format!("{day}:{previous}")
        };
        selected.push((name.to_owned(), index, period));
    }
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    for (name, index, period) in &selected {
        tx.execute(
            "INSERT INTO activity_claims(player,name,period,idx) VALUES(?1,?2,?3,?4)",
            params![id, name, period, *index as i64],
        )?;
        if name != "endless_reward" {
            let claims = player["privateActivities"]["claims"]
                .as_object_mut()
                .ok_or(WriteError::Rejected)?;
            let activity = claims
                .entry(name.clone())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or(WriteError::Rejected)?;
            activity
                .entry(period.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or(WriteError::Rejected)?
                .push(json!(index));
        } else {
            let next = now.checked_add(3_600_000).ok_or(WriteError::Rejected)?;
            player["privateActivities"]["daily"]["repeat"][index.to_string()] = json!(next);
        }
    }
    let counts = rewards
        .grant(player, &entries, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh(tx, player, now)?;
    let events: Vec<Value> = selected
        .iter()
        .map(|(name, index, _)| json!([name, index]))
        .collect();
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'claim_events',?2)",
        params![
            now / 1000,
            json!({"player":id,"events":events,"rewards":counts}).to_string()
        ],
    )?;
    Ok(counts)
}
