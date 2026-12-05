//! Base Dreamland mission and daily card reward panels.
use chrono::{Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ActivityError {
    InvalidProfile,
    Overflow,
}

pub fn refresh(player: &mut Value, now: i64) -> Result<(), ActivityError> {
    let mut copy = player.clone();
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(ActivityError::Overflow)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(ActivityError::Overflow)?;
    let start = now
        .checked_add(25_200_000)
        .ok_or(ActivityError::Overflow)?
        .div_euclid(86_400_000)
        .checked_mul(86_400_000)
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(ActivityError::Overflow)?;
    let end = start
        .checked_add(86_400_000)
        .ok_or(ActivityError::Overflow)?;
    let week_start = start
        .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
        .ok_or(ActivityError::Overflow)?;
    let week_end = week_start
        .checked_add(7 * 86_400_000)
        .ok_or(ActivityError::Overflow)?;
    let daily = &copy["privateActivities"]["daily"];
    let weekly = &copy["privateActivities"]["weekly"];
    let day = daily["day"]
        .as_str()
        .ok_or(ActivityError::InvalidProfile)?
        .to_owned();
    let week = weekly["week"]
        .as_str()
        .ok_or(ActivityError::InvalidProfile)?
        .to_owned();
    let dream_times = weekly["dreamTimes"]
        .as_i64()
        .ok_or(ActivityError::InvalidProfile)?;
    let dream_claimed = copy["privateActivities"]["claims"]["dreamRollQuest"][&week]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let dream_rewards: Vec<Value> = [5,10,20].into_iter().enumerate().map(|(i,target)|json!({"dropListDesc":format!("93x{}",target*10),"needMap":{"dreamRollTimes":target},"status":if dream_claimed.contains(&json!(i)){3}else if dream_times>=target{2}else{1},"desc":""})).collect();
    let dream = json!({"name":"dreamRollQuest","type":"login","desc":"Nhiệm vụ xúc xắc","resId":126,"priority":300,"start_time":week_start,"end_time":week_end,"reachMap":{"dreamRollTimes":dream_times},"rewards":dream_rewards,"isDream":true,"privateClaimPeriod":week});
    let card_claimed = copy["privateActivities"]["claims"]["buyCard7day"][&day]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut reach = serde_json::Map::new();
    let mut rows = Vec::new();
    for (i, (field, amount)) in [
        ("monthCardExpire", 50),
        ("bigMonthCardExpire", 100),
        ("yearCardExpire", 150),
        ("weekCardExpire", 25),
    ]
    .into_iter()
    .enumerate()
    {
        let expires = copy
            .get(field)
            .map_or(Some(0), Value::as_i64)
            .ok_or(ActivityError::InvalidProfile)?;
        reach.insert(field.into(), json!(expires));
        rows.push(json!({"dropListDesc":format!("102x{amount}"),"needMap":{field:now},"status":if card_claimed.contains(&json!(i)){3}else if expires>=now{2}else{1},"desc":""}));
    }
    let cards = json!({"name":"buyCard7day","type":"buyGoods","desc":"Quà thẻ Gem riêng","resId":126,"priority":300,"start_time":start,"end_time":end,"reachMap":reach,"rewards":rows,"privateClaimPeriod":day});
    let map = copy["activity"]["map"]
        .as_object_mut()
        .ok_or(ActivityError::InvalidProfile)?;
    map.insert("dreamRollQuest".into(), dream);
    map.insert("buyCard7day".into(), cards);
    *player = copy;
    Ok(())
}
