//! Profile cosmetics, resource purchases and sign-in rewards.
use crate::{catalog, drops, inventory, rewards::Rewards, state};
use num_bigint::BigInt;
use rand::Rng;
use serde_json::{json, Map, Number, Value};
use std::{collections::HashMap, path::Path, str::FromStr};
#[derive(Debug)]
pub enum PlayerError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct PlayerOps {
    vip: HashMap<i64, Value>,
    ships: Vec<Value>,
    sign: Vec<Value>,
}
impl PlayerOps {
    pub fn load(root: &Path) -> Result<Self, PlayerError> {
        let mut vip = HashMap::new();
        for r in catalog::table(root, "vip").map_err(|_| PlayerError::Data)? {
            vip.insert(num(&r, "level")?, r);
        }
        let ships = catalog::table(root, "ship").map_err(|_| PlayerError::Data)?;
        let mut sign = catalog::table(root, "signIn").map_err(|_| PlayerError::Data)?;
        sign.sort_by_key(|r| r["signInDays"].as_i64().unwrap_or(i64::MAX));
        Ok(Self { vip, ships, sign })
    }
    pub fn apply_with(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        sign_config: &Value,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, PlayerError> {
        let mut p = player.clone();
        let mut temp = Map::new();
        match action {
            "read" | "receive" | "receiveAll" | "removeAllRead" => {
                let mails = p["extra"]["mails"]
                    .as_array_mut()
                    .ok_or(PlayerError::Data)?;
                if action == "removeAllRead" {
                    mails.retain(|m| m["status"] != 2);
                } else {
                    let id = if action == "receiveAll" {
                        None
                    } else {
                        Some(match args.get("mailId") {
                            Some(Value::String(v)) => v.clone(),
                            Some(Value::Number(v)) if v.is_i64() || v.is_u64() => v.to_string(),
                            _ => return Err(PlayerError::Invalid),
                        })
                    };
                    let mut found = false;
                    let mut entries = Vec::new();
                    for mail in mails.iter_mut() {
                        let drop_list = mail["dropList"].as_array().ok_or(PlayerError::Data)?;
                        let selected = if let Some(ref id) = id {
                            match &mail["_id"] {
                                Value::String(v) => v == id,
                                Value::Number(v) => v.to_string() == *id,
                                _ => false,
                            }
                        } else {
                            mail["status"] == 1 && !drop_list.is_empty()
                        };
                        if !selected {
                            continue;
                        }
                        found = true;
                        if mail["status"] != 1 || (action == "read" && !drop_list.is_empty()) {
                            return Err(PlayerError::Locked);
                        }
                        if action != "read" {
                            if args
                                .get("isSys")
                                .is_some_and(|v| truth(v) != truth(&mail["isSys"]))
                            {
                                return Err(PlayerError::Invalid);
                            }
                            entries.extend(drop_list.iter().cloned());
                        }
                        mail["status"] = json!(2);
                    }
                    if !found {
                        return Err(PlayerError::Locked);
                    }
                    if !entries.is_empty() {
                        let awarded = rewards
                            .grant(&mut p, &entries, now)
                            .map_err(|_| PlayerError::Data)?;
                        temp.insert("entityCountMap".into(), awarded);
                    }
                }
            }
            "incOnlineTime" => {
                let seconds = args
                    .get("seconds")
                    .and_then(Value::as_i64)
                    .filter(|v| (1..=60).contains(v))
                    .ok_or(PlayerError::Invalid)?;
                let last = p["privateOnlineClock"]
                    .as_i64()
                    .filter(|v| *v != 0)
                    .ok_or(PlayerError::Locked)?;
                let elapsed = now
                    .checked_sub(last)
                    .and_then(|v| v.checked_add(250))
                    .ok_or(PlayerError::Data)?;
                if elapsed < seconds * 1000 {
                    return Err(PlayerError::Locked);
                }
                let next = last
                    .checked_add(seconds * 1000)
                    .ok_or(PlayerError::Data)?
                    .max(now - 60_000);
                let total = p
                    .get("privateOnlineSeconds")
                    .map_or(Some(0), Value::as_i64)
                    .and_then(|v| v.checked_add(seconds))
                    .ok_or(PlayerError::Data)?;
                p["privateOnlineClock"] = json!(next);
                p["privateOnlineSeconds"] = json!(total);
                let activity_map = p["activity"]["map"]
                    .as_object_mut()
                    .ok_or(PlayerError::Data)?;
                if let Some(activity) = activity_map.get_mut("online_reward") {
                    if !activity.is_null() && activity != &json!({}) {
                        let activity = activity.as_object_mut().ok_or(PlayerError::Data)?;
                        let reach = activity
                            .entry("reachMap")
                            .or_insert_with(|| json!({}))
                            .as_object_mut()
                            .ok_or(PlayerError::Data)?;
                        let online = reach
                            .get("onlineSeconds")
                            .map_or(Some(0), Value::as_i64)
                            .and_then(|v| v.checked_add(seconds))
                            .ok_or(PlayerError::Data)?;
                        reach.insert("onlineSeconds".into(), json!(online));
                        if let Some(rewards) = activity.get_mut("rewards") {
                            for reward in rewards.as_array_mut().ok_or(PlayerError::Data)? {
                                let need = reward["needMap"]["onlineSeconds"]
                                    .as_i64()
                                    .unwrap_or(1_000_000_000);
                                if reward["status"] == 1 && online >= need {
                                    reward["status"] = json!(2);
                                }
                            }
                        }
                    }
                }
            }
            "adReward" => {
                consume_boost(&mut p, 4, now)?;
                let awarded = rewards
                    .grant(&mut p, &[json!({"entityId":119,"count":1,"extra":{}})], now)
                    .map_err(|_| PlayerError::Data)?;
                temp.insert("privateLocalReward".into(), json!(true));
                temp.insert("entityCountMap".into(), awarded);
            }
            "viewAd" => {
                let kind = args
                    .get("type")
                    .and_then(Value::as_i64)
                    .ok_or(PlayerError::Invalid)?;
                create_boost(&mut p, kind, now)?;
                temp.insert("privateLocalReward".into(), json!(true));
                temp.insert("type".into(), json!(kind));
            }
            "setHideEqpt" => {
                p["isHideEqpt"] = json!(args
                    .get("isHideEqpt")
                    .and_then(Value::as_bool)
                    .ok_or(PlayerError::Invalid)?);
            }
            "setPhotoImg" | "setShipImg" | "setTitleImg" | "setChatSkin" => {
                let image = args
                    .get("imgId")
                    .and_then(Value::as_i64)
                    .filter(|n| (0..=1_000_000_000).contains(n))
                    .ok_or(PlayerError::Invalid)?;
                if action == "setPhotoImg" {
                    let roles = p["team"]["roles"].as_object().ok_or(PlayerError::Data)?;
                    let mut owned = false;
                    for role in roles.values() {
                        let row = rewards
                            .entities
                            .get(num(role, "kindId")?)
                            .map_err(|_| PlayerError::Data)?;
                        if row["imgId"].as_i64() == Some(image) {
                            owned = true;
                            break;
                        }
                    }
                    if !owned {
                        return Err(PlayerError::Locked);
                    }
                    p["photoInfo"]["photoImgId"] = json!(image);
                } else if action == "setShipImg" {
                    let mut owned = image == 900
                        || image == 901
                        || p["frameIds"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v.as_i64() == Some(image)));
                    let items = p["bag"]["items"].as_object().ok_or(PlayerError::Data)?;
                    for ship in &self.ships {
                        let id = num(ship, "kindId")?;
                        let img = ship.get("imgId").and_then(Value::as_i64).unwrap_or(id);
                        if img == image && items.values().any(|v| v["kindId"].as_i64() == Some(id))
                        {
                            owned = true;
                        }
                    }
                    if !owned {
                        return Err(PlayerError::Locked);
                    }
                    p["photoInfo"]["shipImgId"] = json!(image);
                } else if action == "setTitleImg" {
                    if image != 0 {
                        let grant = p["titleInfoMap"]
                            .get(image.to_string())
                            .ok_or(PlayerError::Locked)?;
                        let expires = grant["expireTime"].as_i64().unwrap_or(0);
                        if expires != 0 && expires < now {
                            return Err(PlayerError::Locked);
                        }
                    }
                    p["photoInfo"]["titleImgId"] = json!(image);
                } else {
                    if !p["chatSkinIds"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v.as_i64() == Some(image)))
                    {
                        return Err(PlayerError::Locked);
                    }
                    p["photoInfo"]["chatImgId"] = json!(image);
                }
            }
            "buyActionPoint" | "buySkillPoint" | "buyCoin" => {
                let local = match args.get("isAd") {
                    None => false,
                    Some(Value::Bool(v)) => *v,
                    _ => return Err(PlayerError::Invalid),
                };
                if local {
                    if action == "buySkillPoint" {
                        return Err(PlayerError::Invalid);
                    }
                    consume_boost(&mut p, if action == "buyActionPoint" { 7 } else { 8 }, now)?;
                    temp.insert("privateLocalReward".into(), json!(true));
                }
                let vip = self
                    .vip
                    .get(&num(&p["vip"], "level")?)
                    .ok_or(PlayerError::Data)?;
                if action == "buyActionPoint" {
                    let count = p["vip"]["buyActionPointTimes"].as_i64().unwrap_or(0);
                    if count < 0 {
                        return Err(PlayerError::Data);
                    }
                    if !local && count >= num(vip, "buyActionPointTimes")? {
                        return Err(PlayerError::Locked);
                    }
                    let costs = [0, 50, 50, 50, 100, 100, 100, 200, 200, 200, 400];
                    if !local {
                        spend(
                            &mut p,
                            102,
                            costs[((count + 1) as usize).min(costs.len() - 1)],
                            now,
                        )?;
                        p["vip"]["buyActionPointTimes"] = json!(count + 1);
                    }
                    add(&mut p, "actionPoint", 120)?;
                } else if action == "buySkillPoint" {
                    let count = p["vip"]["buySkillPointTimes"].as_i64().unwrap_or(0);
                    let cfg = rewards
                        .entities
                        .constants()
                        .pointer("/server/PLAYER/CONSTS")
                        .ok_or(PlayerError::Data)?;
                    let costs = cfg["BUY_SKILL_COST_GEMS"]
                        .as_array()
                        .ok_or(PlayerError::Data)?;
                    if count < 0 || count as usize >= costs.len() - 1 {
                        return Err(PlayerError::Locked);
                    }
                    spend(
                        &mut p,
                        102,
                        costs[(count + 1) as usize]
                            .as_i64()
                            .ok_or(PlayerError::Data)?,
                        now,
                    )?;
                    p["vip"]["buySkillPointTimes"] = json!(count + 1);
                    add(&mut p, "skillPoint", num(cfg, "BUY_SKILL_POINT")?)?;
                } else {
                    let count = p["vip"]["buyCoinTimes"].as_i64().unwrap_or(0);
                    let costs = [
                        0, 10, 20, 20, 20, 40, 40, 40, 40, 40, 100, 100, 100, 100, 100, 100, 100,
                        100, 100, 100, 200,
                    ];
                    if count < 0 || !local && count as usize >= costs.len() - 1 {
                        return Err(PlayerError::Locked);
                    }
                    let cost = costs[((count + 1) as usize).min(costs.len() - 1)];
                    if !local {
                        spend(&mut p, 102, cost, now)?
                    }
                    let n = below(1_000_000);
                    if n >= 1_000_000 {
                        return Err(PlayerError::Data);
                    }
                    let roll = n as f64 / 1_000_000.0;
                    let ratio = if roll <= 0.001 {
                        10
                    } else if roll <= 0.011 {
                        5
                    } else if roll <= 0.061 {
                        3
                    } else if roll <= 0.211 {
                        2
                    } else {
                        1
                    };
                    let amount = (((30000 + 100 * num(&p, "level")?) as f64)
                        * (cost as f64).powf(0.35)
                        / 2.23)
                        .floor() as i64
                        * ratio;
                    add(&mut p, "coin", amount)?;
                    if !local {
                        p["vip"]["buyCoinTimes"] = json!(count + 1)
                    }
                    temp.insert("getCoin".into(), json!(amount));
                    temp.insert("ratio".into(), json!(ratio));
                    temp.insert("costGem".into(), json!(if local { 0 } else { cost }));
                }
                state::refresh_time(&mut p, now).map_err(|_| PlayerError::Data)?;
            }
            "signIn" => {
                if !event_open(sign_config, now / 1000)? {
                    return Err(PlayerError::Locked);
                }
                let local = match args.get("isAd") {
                    None => false,
                    Some(Value::Bool(v)) => *v,
                    _ => return Err(PlayerError::Invalid),
                };
                if local {
                    consume_boost(&mut p, 2, now)?;
                    temp.insert("privateLocalReward".into(), json!(true));
                }
                let day = p["privateDay"]
                    .as_str()
                    .ok_or(PlayerError::Data)?
                    .to_owned();
                if p["privateSignInDay"].as_str() == Some(day.as_str()) {
                    return Err(PlayerError::Locked);
                }
                let next = num(&p, "signInDays")?
                    .checked_add(1)
                    .ok_or(PlayerError::Data)?;
                let row = self
                    .sign
                    .iter()
                    .find(|r| r["signInDays"].as_i64() == Some(next))
                    .ok_or(PlayerError::Locked)?;
                let threshold = row["doubleVip"].as_i64().unwrap_or(0);
                let mut mult = if threshold != 0 && num(&p["vip"], "level")? >= threshold {
                    2
                } else {
                    1
                };
                if local {
                    mult *= 2
                }
                let mut entries =
                    drops::description(&row["dropListDesc"]).map_err(|_| PlayerError::Data)?;
                for e in &mut entries {
                    e["count"] = json!(num(e, "count")?
                        .checked_mul(mult)
                        .ok_or(PlayerError::Data)?);
                }
                let awarded = rewards
                    .grant(&mut p, &entries, now)
                    .map_err(|_| PlayerError::Data)?;
                p["signInDays"] = json!(next);
                p["signInTime"] = json!(now);
                p["privateSignInDay"] = json!(day);
                temp.insert("entityCountMap".into(), awarded);
            }
            _ => return Err(PlayerError::Invalid),
        }
        *player = p;
        Ok(Value::Object(temp))
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        config: &Value,
        now: i64,
    ) -> Result<Value, PlayerError> {
        let mut rng = rand::rngs::OsRng;
        self.apply_with(rewards, player, action, args, config, now, &mut |n| {
            rng.gen_range(0..n)
        })
    }
}
fn num(v: &Value, k: &str) -> Result<i64, PlayerError> {
    v[k].as_i64().ok_or(PlayerError::Data)
}
fn add(p: &mut Value, k: &str, n: i64) -> Result<(), PlayerError> {
    let value = BigInt::from_str(&p[k].as_number().ok_or(PlayerError::Data)?.to_string())
        .map_err(|_| PlayerError::Data)?
        + BigInt::from(n);
    p[k] = Value::Number(Number::from_str(&value.to_string()).map_err(|_| PlayerError::Data)?);
    Ok(())
}
fn truth(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64().is_some_and(|v| v != 0.0),
        Value::String(v) => !v.is_empty(),
        Value::Array(v) => !v.is_empty(),
        Value::Object(v) => !v.is_empty(),
    }
}
fn spend(p: &mut Value, k: i64, n: i64, now: i64) -> Result<(), PlayerError> {
    inventory::consume(p, k, n, now).map_err(|_| PlayerError::Insufficient)
}
/// Issue the same single-use local boost as the existing server.
fn create_boost(p: &mut Value, kind: i64, now: i64) -> Result<(), PlayerError> {
    let cap = match kind {
        1 => 3,
        2 | 3 | 5 | 7 | 8 => 1,
        4 => 4,
        6 => 3,
        _ => return Err(PlayerError::Invalid),
    };
    let day = p["privateDay"]
        .as_str()
        .ok_or(PlayerError::Data)?
        .to_owned();
    let day_number = |timestamp: i64| -> i64 { (timestamp + 25_200_000).div_euclid(86_400_000) };
    let key = kind.to_string();
    if p.get("adViewTimeMap").is_none() {
        p["adViewTimeMap"] = json!({});
    }
    if p.get("privateLocalBoosts").is_none() {
        p["privateLocalBoosts"] = json!({});
    }
    let pending = &p["privateLocalBoosts"][&key];
    if pending["day"].as_str() == Some(&day)
        && pending["expires"].as_i64().is_some_and(|v| v >= now)
    {
        return Err(PlayerError::Locked);
    }
    let history_map = p["adViewTimeMap"]
        .as_object_mut()
        .ok_or(PlayerError::Data)?;
    let history = history_map
        .entry(key.clone())
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or(PlayerError::Data)?;
    if history.iter().any(|v| v.as_i64().is_none()) {
        return Err(PlayerError::Data);
    }
    history.retain(|v| day_number(v.as_i64().unwrap()) == day_number(now));
    if history.len() >= cap
        || (kind == 4
            && history
                .last()
                .and_then(Value::as_i64)
                .is_some_and(|last| now - last < 21_600_000))
    {
        return Err(PlayerError::Locked);
    }
    history.push(json!(now));
    let boosts = p["privateLocalBoosts"]
        .as_object_mut()
        .ok_or(PlayerError::Data)?;
    boosts.insert(key, json!({"day":day,"expires":now + 3_600_000}));
    Ok(())
}
pub(crate) fn consume_boost(p: &mut Value, kind: i64, now: i64) -> Result<(), PlayerError> {
    let day = p["privateDay"]
        .as_str()
        .ok_or(PlayerError::Data)?
        .to_owned();
    let boosts = p
        .get_mut("privateLocalBoosts")
        .and_then(Value::as_object_mut)
        .ok_or(PlayerError::Locked)?;
    let key = kind.to_string();
    let token = boosts.get(&key).ok_or(PlayerError::Locked)?;
    if token["day"].as_str() != Some(day.as_str())
        || token["expires"].as_i64().is_none_or(|n| n < now)
    {
        return Err(PlayerError::Locked);
    }
    boosts.shift_remove(&key);
    Ok(())
}
fn event_open(cfg: &Value, now: i64) -> Result<bool, PlayerError> {
    if cfg["enabled"] == false {
        return Ok(false);
    }
    if cfg.get("start").is_none() {
        return Ok(true);
    }
    let start = num(cfg, "start")?;
    let end = num(cfg, "end")?;
    let step = match cfg["repeat"].as_str().unwrap_or("none") {
        "daily" => 86400,
        "weekly" => 604800,
        _ => 0,
    };
    let offset = if step > 0 {
        ((now - start).div_euclid(step)).max(0) * step
    } else {
        0
    };
    let until = cfg["until"].as_i64().unwrap_or(0);
    Ok(cfg["deleted"] != true
        && start + offset <= now
        && now < end + offset
        && (until == 0 || now < until))
}

#[cfg(test)]
mod boost_tests {
    use super::*;
    #[test]
    fn local_boost_is_single_use_and_daily_limited() {
        let now = 1_700_000_000_000;
        let mut p = json!({"privateDay":"2023-11-15"});
        create_boost(&mut p, 7, now).unwrap();
        assert!(create_boost(&mut p, 7, now).is_err());
        consume_boost(&mut p, 7, now).unwrap();
        assert!(consume_boost(&mut p, 7, now).is_err());
        assert!(create_boost(&mut p, 7, now).is_err());
        p["privateDay"] = json!("2023-11-16");
        create_boost(&mut p, 7, now + 86_400_000).unwrap();
    }
    #[test]
    fn point_boost_has_six_hour_cooldown() {
        let now = 1_700_000_000_000;
        let mut p = json!({"privateDay":"2023-11-15"});
        create_boost(&mut p, 4, now).unwrap();
        consume_boost(&mut p, 4, now).unwrap();
        assert!(create_boost(&mut p, 4, now + 1000).is_err());
        create_boost(&mut p, 4, now + 21_600_000).unwrap();
    }
}
