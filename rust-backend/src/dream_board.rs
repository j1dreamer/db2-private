//! Dreamland board generation and transactional dice rolls.
use crate::{
    activity_config, custom_event_rules, dream_rotation, dream_step, inventory, rewards::Rewards,
    storage::WriteError,
};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rand::Rng;
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
fn cfg(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
pub fn refresh(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    offers: &Value,
    now: i64,
) -> Result<(), WriteError> {
    let config = cfg(tx, "dream")?;
    let quest = cfg(tx, "dreamRollQuest")?;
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
    let mut start = day
        .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
        .ok_or(WriteError::Rejected)?;
    let mut end = start.checked_add(604_800_000).ok_or(WriteError::Rejected)?;
    let scheduled = if config.get("start").is_some() {
        let w = custom_event_rules::window(&config, now.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        start = w.start.checked_mul(1000).ok_or(WriteError::Rejected)?;
        end = w.end.checked_mul(1000).ok_or(WriteError::Rejected)?;
        Some(w)
    } else {
        None
    };
    if !activity_config::is_open(&config, now).map_err(|_| WriteError::Rejected)? {
        start = 0;
        end = 1;
    }
    let options = &config["options"];
    refresh_shop(p, offers, &config, now)?;
    let tiles = options["tiles"].as_array();
    let mut defaults = true;
    if let Some(tiles) = tiles {
        if tiles.len() != 4 {
            return Err(WriteError::Rejected);
        }
        let desc = tiles
            .iter()
            .map(|v| activity_config::description(v).map_err(|_| WriteError::Rejected))
            .collect::<Result<Vec<_>, _>>()?;
        defaults = desc == ["101x5000", "20001x5", "93x10", "23001x5"]
            || desc == ["333x1", "50670x10", "50680x10", "50320x10"];
    }
    let mut map = Map::new();
    for pos in 1..=58 {
        let value = if [4, 13, 23, 35, 50].contains(&pos) {
            "event".to_string()
        } else if defaults {
            dream_rotation::default_tile(pos)
                .map_err(|_| WriteError::Rejected)?
                .to_string()
        } else {
            activity_config::description(&tiles.ok_or(WriteError::Rejected)?[(pos - 1) % 4])
                .map_err(|_| WriteError::Rejected)?
        };
        map.insert(pos.to_string(), json!(value));
    }
    if let Some(board) = options["board"].as_object() {
        for (key, value) in board {
            let n = key
                .parse::<usize>()
                .ok()
                .filter(|v| (1..=58).contains(v))
                .ok_or(WriteError::Rejected)?;
            map.insert(
                n.to_string(),
                if value == "event" {
                    json!("event")
                } else {
                    json!(activity_config::description(value).map_err(|_| WriteError::Rejected)?)
                },
            );
        }
    }
    let fill = if tiles.is_some() {
        activity_config::description(&options["lap"]).map_err(|_| WriteError::Rejected)?
    } else {
        "93x100".to_string()
    };
    let rotation = dream_rotation::config(&rewards.dream_defaults, &options["rotation"])
        .map_err(|_| WriteError::Rejected)?;
    let mut map = Value::Object(map);
    dream_rotation::apply(&mut map, &rotation, &rewards.entities, now.div_euclid(1000))
        .map_err(|_| WriteError::Rejected)?;
    let dream = p["privateActivities"]["weekly"]["dream"]
        .as_object()
        .cloned()
        .ok_or(WriteError::Rejected)?;
    let mut view = dream;
    view.insert(
        "activityItem".into(),
        json!({"start_time":start,"end_time":end,"fillReward":fill,"rewardMap":map}),
    );
    p["activity"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert("dream".into(), Value::Object(view));
    if let Some(w) = scheduled.filter(|_| quest.get("start").is_none()) {
        if p["activity"]["map"]["dreamRollQuest"].is_object() {
            let period = format!("dream:{}", w.start);
            let claimed = p["privateActivities"]["claims"]["dreamRollQuest"][&period]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let times = p["privateActivities"]["weekly"]["dreamTimes"]
                .as_i64()
                .ok_or(WriteError::Rejected)?;
            let panel = p["activity"]["map"]["dreamRollQuest"]
                .as_object_mut()
                .ok_or(WriteError::Rejected)?;
            panel.insert("privateClaimPeriod".into(), json!(period));
            panel.insert(
                "start_time".into(),
                json!(w.start.checked_mul(1000).ok_or(WriteError::Rejected)?),
            );
            panel.insert(
                "end_time".into(),
                json!(w.end.checked_mul(1000).ok_or(WriteError::Rejected)?),
            );
            for (i, row) in panel
                .get_mut("rewards")
                .and_then(Value::as_array_mut)
                .ok_or(WriteError::Rejected)?
                .iter_mut()
                .enumerate()
            {
                let need = row["needMap"]["dreamRollTimes"]
                    .as_i64()
                    .ok_or(WriteError::Rejected)?;
                row["status"] = json!(if claimed.contains(&json!(i)) {
                    3
                } else if w.active && times >= need {
                    2
                } else {
                    1
                });
            }
        }
    }
    Ok(())
}

fn refresh_shop(p: &mut Value, offers: &Value, config: &Value, now: i64) -> Result<(), WriteError> {
    let mut rows = Vec::new();
    let mut reach = Map::new();
    let mut bounds = None;
    if config["options"]["linkDiceShop"] == true
        && activity_config::is_open(config, now).map_err(|_| WriteError::Rejected)?
    {
        for id in [5, 6] {
            let offer = &offers[id.to_string()];
            if offer.is_null()
                || offer["allowGem"] == false
                || !activity_config::is_open(offer, now).map_err(|_| WriteError::Rejected)?
            {
                continue;
            }
            let start = offer["start"].as_i64().ok_or(WriteError::Rejected)?;
            let end = offer["end"].as_i64().ok_or(WriteError::Rejected)?;
            bounds = Some((start, end));
            let used = p["privateCommerce"]["counts"][format!("goods:{id}")]
                .as_i64()
                .unwrap_or(0);
            let limit = offer["limit"]
                .as_i64()
                .filter(|v| *v >= 0)
                .ok_or(WriteError::Rejected)?;
            let next = used.checked_add(1).ok_or(WriteError::Rejected)?;
            let key = format!("buyGoods_{id}");
            reach.insert(key.clone(), json!(used));
            rows.push(json!({"dropListDesc":offer["rewards"],"needMap":{key:next},"status":if used<limit{1}else{3},"desc":format!("Đã mua {used}/{limit} · Còn {}",(limit-used).max(0)),"buyMaxTimes":limit,"buyTimes":used}));
        }
    }
    let maps = p["activity"]["map"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    if let Some((start, end)) = bounds.filter(|_| !rows.is_empty()) {
        maps.insert("privateDreamDiceShop".into(),json!({"name":"privateDreamDiceShop","type":"buyGoods","desc":"Shop xúc xắc · Gem","resId":126,"priority":100,"start_time":start.checked_mul(1000).ok_or(WriteError::Rejected)?,"end_time":end.checked_mul(1000).ok_or(WriteError::Rejected)?,"reachMap":reach,"rewards":rows,"isDream":true}));
    } else {
        maps.shift_remove("privateDreamDiceShop");
    }
    Ok(())
}
pub fn roll(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Map<String, Value>, WriteError> {
    let config = cfg(tx, "dream")?;
    if !activity_config::is_open(&config, now).map_err(|_| WriteError::Rejected)? {
        return Err(WriteError::Rejected);
    }
    let gold = args.get("diyPoint").is_some_and(|v| !v.is_null());
    inventory::consume(p, if gold { 95 } else { 94 }, 1, now).map_err(|_| WriteError::Rejected)?;
    let board = p["activity"]["dream"]["activityItem"].clone();
    let weekly = p["privateActivities"]["weekly"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let mut rng = rand::rngs::OsRng;
    let mut state = Value::Object(weekly.clone());
    let (loot, temp) =
        dream_step::roll(&mut state, &board, args, now, &mut |n| rng.gen_range(0..n))
            .map_err(|_| WriteError::Rejected)?;
    *weekly = state.as_object().cloned().ok_or(WriteError::Rejected)?;
    if config.get("start").is_some() {
        p["privateActivities"]["managedDream"]["dream"] =
            p["privateActivities"]["weekly"]["dream"].clone();
        p["privateActivities"]["managedDream"]["times"] =
            p["privateActivities"]["weekly"]["dreamTimes"].clone();
    }
    let counts = rewards
        .grant(p, &loot, now)
        .map_err(|_| WriteError::Rejected)?;
    let player = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",rusqlite::params![now/1000,json!({"player":player,"route":"logic.playerHandler.dreamRoll","args":args,"rewards":loot}).to_string()])?;
    let mut temp = temp.as_object().cloned().ok_or(WriteError::Rejected)?;
    temp.insert("dropList".into(), json!(loot));
    if !loot.is_empty() {
        temp.insert("entityCountMap".into(), counts);
    }
    Ok(temp)
}
#[cfg(test)]
mod shop_tests {
    use super::*;
    #[test]
    fn dice_shop_filters_offers_and_shows_limit() {
        let mut player = json!({"privateCommerce":{"counts":{"goods:5":2}},"activity":{"map":{}}});
        let config = json!({"options":{"linkDiceShop":true}});
        let offers = json!({"5":{"enabled":true,"start":1,"end":1000,"limit":2,"rewards":"94x1"},"6":{"enabled":true,"start":1,"end":1000,"limit":5,"rewards":"95x1","allowGem":false}});
        refresh_shop(&mut player, &offers, &config, 100_000).unwrap();
        let shop = &player["activity"]["map"]["privateDreamDiceShop"];
        assert_eq!(shop["rewards"].as_array().unwrap().len(), 1);
        assert_eq!(shop["rewards"][0]["status"], 3);
        assert_eq!(shop["rewards"][0]["buyTimes"], 2);
        assert_eq!(shop["reachMap"]["buyGoods_5"], 2);
        refresh_shop(&mut player, &offers, &config, 1_000_000).unwrap();
        assert!(player["activity"]["map"]
            .get("privateDreamDiceShop")
            .is_none());
    }
}
