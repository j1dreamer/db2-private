//! SP wish banner selection and primary panel state.
use crate::{activity_config, inventory_grant::Entities, storage::WriteError};
use chrono::{Duration, TimeZone, Utc};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Value};

fn read(tx: &Transaction<'_>, key: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row("SELECT data FROM ops_records WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    raw.map(|v| serde_json::from_str(&v).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
/// Return (configured banner count, active banner) to distinguish an empty
/// schedule from a schedule with no currently active event.
pub fn current(tx: &Transaction<'_>, now: i64) -> Result<(usize, Option<Value>), WriteError> {
    let cfg = read(tx, "sp-banners")?;
    let banners = match cfg.get("banners") {
        Some(value) => value.as_array().cloned().ok_or(WriteError::Rejected)?,
        None => Vec::new(),
    };
    let activity = read(tx, "activity:privateSpWish")?;
    if !activity_config::is_open(&activity, now).map_err(|_| WriteError::Rejected)? {
        return Ok((banners.len(), None));
    }
    for banner in &banners {
        let start = banner["start"].as_i64().ok_or(WriteError::Rejected)?;
        let end = banner["end"].as_i64().ok_or(WriteError::Rejected)?;
        if banner["enabled"] == true && start <= now.div_euclid(1000) && now.div_euclid(1000) < end
        {
            return Ok((banners.len(), Some(banner.clone())));
        }
    }
    Ok((banners.len(), None))
}
fn pool_desc(pool: &[Value]) -> Result<String, WriteError> {
    let mut result = Vec::new();
    for row in pool {
        let weight = row["weight"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected)?;
        result.push(format!(
            "{}_W{weight}",
            activity_config::description(&json!([row])).map_err(|_| WriteError::Rejected)?
        ));
    }
    Ok(result.join(","))
}
fn default_pool() -> Vec<Value> {
    let mut pool = vec![json!({"entityId":105504,"count":1,"extra":{"star":3},"weight":5})];
    pool.extend(
        [
            (20001, 20, 25),
            (23001, 20, 25),
            (119, 1, 20),
            (120, 1, 10),
            (21001, 5, 15),
        ]
        .into_iter()
        .map(|(id, n, w)| json!({"entityId":id,"count":n,"extra":{},"weight":w})),
    );
    pool
}
pub fn refresh(
    tx: &Transaction<'_>,
    p: &mut Value,
    entities: &Entities,
    now: i64,
) -> Result<(), WriteError> {
    let cfg = read(tx, "activity:privateSpWish")?;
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
    use chrono::Datelike;
    let week_start = day
        .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
        .ok_or(WriteError::Rejected)?;
    let week_end = week_start
        .checked_add(604_800_000)
        .ok_or(WriteError::Rejected)?;
    let options = &cfg["options"];
    let luck = p["privateActivities"]["weekly"]["spLuck"]
        .as_i64()
        .ok_or(WriteError::Rejected)?;
    let gem = p["privateActivities"]["daily"]["spGem"]
        .as_i64()
        .ok_or(WriteError::Rejected)?;
    let times = p["privateActivities"]["weekly"]["spTimes"]
        .as_i64()
        .ok_or(WriteError::Rejected)?;
    let mut panel = json!({"name":"privateSpWish","type":"spWish","desc":"Điều ước SP","resId":126,"priority":300,"start_time":week_start,"end_time":week_end,"reachMap":{"wishTimes":luck,"spWishGemTimes":gem},"rewards":[],"spClassId":55,"maxLuck":options["maxLuck"].as_i64().unwrap_or(20),"costGem":options["costGem"].as_i64().unwrap_or(300),"costGemMaxTiems":options["dailyGemLimit"].as_i64().unwrap_or(10),"rdDropListDesc":pool_desc(&default_pool())?});
    if cfg.get("start").is_some() {
        let w = crate::custom_event_rules::window(&cfg, now.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        panel["start_time"] = json!(w.start.checked_mul(1000).ok_or(WriteError::Rejected)?);
        panel["end_time"] = json!(w.end.checked_mul(1000).ok_or(WriteError::Rejected)?);
    }
    if !activity_config::is_open(&cfg, now).map_err(|_| WriteError::Rejected)? {
        panel["start_time"] = json!(0);
        panel["end_time"] = json!(1);
    }
    let (count, active) = current(tx, now)?;
    let mut rank_times = times;
    // Stale banner entries cannot remain selectable after a rollover.
    p["activity"]["map"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .retain(|k, _| !k.starts_with("spEvent_"));
    p["activity"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .remove("spWishRankAllServer");
    if count > 0 && active.is_none() {
        panel["start_time"] = json!(0);
        panel["end_time"] = json!(1);
        rank_times = 0;
    }
    let active_for_offers = active.clone();
    if let Some(b) = active {
        let id = b["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(WriteError::Rejected)?;
        let role = b["roleId"].as_i64().ok_or(WriteError::Rejected)?;
        let class = entities.get(role).map_err(|_| WriteError::Rejected)?["classId"]
            .as_i64()
            .ok_or(WriteError::Rejected)?;
        let today = local.format("%Y-%m-%d").to_string();
        let campaigns = p["privateActivities"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .entry("spCampaigns")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(WriteError::Rejected)?;
        let state=campaigns.entry(id).or_insert_with(||json!({"days":[],"luck":0,"times":0,"gemDay":"","gemTimes":0,"claims":{},"offers":{},"credit":0}));
        let days = state["days"].as_array_mut().ok_or(WriteError::Rejected)?;
        if !days.contains(&json!(today)) {
            days.push(json!(today));
        }
        if state["gemDay"] != today {
            state["gemDay"] = json!(today);
            state["gemTimes"] = json!(0);
        }
        let luck = state["luck"].as_i64().ok_or(WriteError::Rejected)?;
        let gem = state["gemTimes"].as_i64().ok_or(WriteError::Rejected)?;
        rank_times = state["times"].as_i64().ok_or(WriteError::Rejected)?;
        let a = b["start"]
            .as_i64()
            .and_then(|v| v.checked_mul(1000))
            .ok_or(WriteError::Rejected)?;
        let z = b["end"]
            .as_i64()
            .and_then(|v| v.checked_mul(1000))
            .ok_or(WriteError::Rejected)?;
        panel = json!({"name":"privateSpWish","type":"spWish","desc":"Điều ước SP","resId":126,"priority":100,"start_time":a,"end_time":z,"reachMap":{"wishTimes":luck,"spWishGemTimes":gem},"rewards":[],"spClassId":class,"maxLuck":b["maxLuck"],"costGem":b["costGem"],"costGemMaxTiems":b["dailyGemLimit"],"rdDropListDesc":pool_desc(b["pool"].as_array().ok_or(WriteError::Rejected)?)?});
        let ranks=b["ranking"].as_array().cloned().unwrap_or_default().iter().map(|r|Ok(json!({"dropListDesc":activity_config::description(&r["rewards"]).map_err(|_|WriteError::Rejected)?,"needMap":{},"status":1,"desc":"","rankBegin":r["rankBegin"],"rankEnd":r["rankEnd"],"limit":0}))).collect::<Result<Vec<_>,WriteError>>()?;
        p["activity"]["spWishRankAllServer"] = json!({"name":format!("spWishRankAllServer_{id}"),"type":"rank","desc":"BXH Ước Nguyện · thưởng qua thư","resId":126,"priority":200,"start_time":a,"end_time":z,"reachMap":{},"rewards":ranks,"spClassId":class,"regionMap":{},"limitDesc":""});
    }
    p["activity"]["map"]["privateSpWish"] = panel;
    p.as_object_mut()
        .ok_or(WriteError::Rejected)?
        .entry("rankScores")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert("sp_wish_times".into(), json!(rank_times));
    crate::sp_offers::refresh(p, active_for_offers.as_ref(), entities)?;
    if let Some(banner) = active_for_offers.as_ref() {
        crate::sp_panels::refresh(tx, p, banner, entities)?;
    }
    Ok(())
}

pub fn wish(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &crate::rewards::Rewards,
    args: &serde_json::Map<String, Value>,
    now: i64,
) -> Result<serde_json::Map<String, Value>, WriteError> {
    use rand::Rng;
    let cfg = read(tx, "activity:privateSpWish")?;
    if !activity_config::is_open(&cfg, now).map_err(|_| WriteError::Rejected)? {
        return Err(WriteError::Rejected);
    }
    let (count, banner) = current(tx, now)?;
    if count > 0 && banner.is_none() {
        return Err(WriteError::Rejected);
    }
    let mut rng = rand::rngs::OsRng;
    let result = crate::sp_wish_core::execute(p, rewards, banner.as_ref(), args, now, &mut |n| {
        rng.gen_range(0..n)
    })
    .map_err(|_| WriteError::Rejected)?;
    let id = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",rusqlite::params![now/1000,json!({"player":id,"route":"logic.playerHandler.spWish","args":args,"rewards":result["dropList"]}).to_string()])?;
    result.as_object().cloned().ok_or(WriteError::Rejected)
}
