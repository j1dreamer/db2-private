//! Daily and weekly activity state plus the base activity-point panel.
//! Live-ops overrides and the complete activity refresh are not yet connected.
use chrono::{Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ActivityError {
    InvalidProfile,
    Overflow,
}

pub fn refresh(
    player: &mut Value,
    now_ms: i64,
    managed_dream_start: Option<i64>,
) -> Result<(), ActivityError> {
    let local = Utc
        .timestamp_millis_opt(now_ms)
        .single()
        .ok_or(ActivityError::Overflow)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(ActivityError::Overflow)?;
    let date = local.date_naive();
    let day = date.format("%Y-%m-%d").to_string();
    let week = date
        .checked_sub_signed(Duration::days(date.weekday().num_days_from_monday() as i64))
        .ok_or(ActivityError::Overflow)?
        .format("%Y-%m-%d")
        .to_string();
    let start = now_ms
        .checked_add(25_200_000)
        .ok_or(ActivityError::Overflow)?
        .div_euclid(86_400_000)
        .checked_mul(86_400_000)
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(ActivityError::Overflow)?;
    let end = start
        .checked_add(86_400_000)
        .ok_or(ActivityError::Overflow)?;
    let mut copy = player.clone();
    let daily_points = copy["task"]["dailyActivePoint"]
        .as_i64()
        .ok_or(ActivityError::InvalidProfile)?;
    if copy.get("privateActivities").is_none() {
        copy["privateActivities"] = json!({});
    }
    let state = copy["privateActivities"]
        .as_object_mut()
        .ok_or(ActivityError::InvalidProfile)?;
    let daily = state.entry("daily").or_insert_with(|| json!({}));
    if daily["day"].as_str() != Some(&day) {
        *daily = json!({"day":day,"filled":0,"spGem":0,"dial":{},"repeat":{}});
    }
    let weekly = state.entry("weekly").or_insert_with(|| json!({}));
    if weekly["week"].as_str() != Some(&week) {
        *weekly = json!({"week":week,"loginDays":[],"filled":0,"score":{},"boxes":{},"dream":{"curPos":0,"logs":[]},"dreamTimes":0,"spLuck":0,"spTimes":0});
    }
    if weekly["recruitScoreV2"] != true {
        if let Some(score) = weekly["score"].get("scorePoint1") {
            let value = score
                .as_i64()
                .ok_or(ActivityError::InvalidProfile)?
                .checked_mul(10)
                .ok_or(ActivityError::Overflow)?;
            weekly["score"]["scorePoint1"] = json!(value);
        }
        weekly["recruitScoreV2"] = json!(true);
    }
    if let Some(start) = managed_dream_start {
        let managed = state.entry("managedDream").or_insert_with(|| json!({}));
        let cycle = start.to_string();
        if managed["cycle"].as_str() != Some(&cycle) {
            *managed = json!({"cycle":cycle,"dream":{"curPos":0,"logs":[]},"times":0});
        }
        let dream = managed["dream"].clone();
        let times = managed["times"].clone();
        let weekly = &mut state["weekly"];
        weekly["dream"] = dream;
        weekly["dreamTimes"] = times;
    }
    let weekly = &mut state["weekly"];
    let login = weekly["loginDays"]
        .as_array_mut()
        .ok_or(ActivityError::InvalidProfile)?;
    if !login.iter().any(|v| v.as_str() == Some(&day)) {
        login.push(json!(day));
    }
    let claims = state.entry("claims").or_insert_with(|| json!({}));
    let claimed = claims["task_active"][&day]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let filled = state["daily"]["filled"]
        .as_i64()
        .ok_or(ActivityError::InvalidProfile)?;
    let active = daily_points
        .checked_add(filled)
        .ok_or(ActivityError::Overflow)?
        .min(100);
    let mut rewards = Vec::new();
    for (index, (target, letter)) in [(20, 125), (40, 145), (60, 151), (80, 157), (100, 125)]
        .into_iter()
        .enumerate()
    {
        rewards.push(json!({"dropListDesc":format!("113x3,20001x50,121x30,124x30,{letter}x3"),"needMap":{"taskActivePoint":target},"status":if claimed.contains(&json!(index)) {3} else if active>=target {2} else {1},"desc":""}));
    }
    let panel = json!({"name":"task_active","type":"taskActive","desc":"Nhiệm vụ năng động","resId":126,"priority":300,"start_time":start,"end_time":end,"reachMap":{"taskActivePoint":active},"rewards":rewards,"privateClaimPeriod":day,"advanced":{"reachMap":{"buyGoodsId_604_times":0},"rewards":[]}});
    copy["activity"]["map"]
        .as_object_mut()
        .ok_or(ActivityError::InvalidProfile)?
        .insert("task_active".into(), panel);
    *player = copy;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_activity_state_is_atomic() {
        let mut player = json!({"task":{"dailyActivePoint":10},"privateActivities":{"daily":{"day":"2027-01-15","filled":"bad"}},"activity":{"map":{}}});
        let before = player.clone();
        assert!(refresh(&mut player, 1_800_000_000_000, None).is_err());
        assert_eq!(player, before);
    }
}
