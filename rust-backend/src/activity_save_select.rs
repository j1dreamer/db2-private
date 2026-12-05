//! Base save-gem, daily save-gem and selectable reward panels.
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ActivityError {
    InvalidProfile,
    Overflow,
}

pub fn refresh(player: &mut Value, now: i64) -> Result<(), ActivityError> {
    let mut copy = player.clone();
    let state = &copy["privateActivities"];
    let day = state["daily"]["day"]
        .as_str()
        .ok_or(ActivityError::InvalidProfile)?
        .to_owned();
    let saved = state
        .get("saved")
        .map_or(Some(0), Value::as_i64)
        .ok_or(ActivityError::InvalidProfile)?;
    let level = copy["level"]
        .as_i64()
        .ok_or(ActivityError::InvalidProfile)?;
    let selected = match state.get("selected") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .filter(|n| *n < 3)
                .ok_or(ActivityError::InvalidProfile)? as usize,
        ),
    };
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
    let claims = |name: &str, period: &str| -> Vec<Value> {
        state["claims"][name][period]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let save_claims = claims("saveGemUpgradeLevel", "lifetime");
    let save_rows:Vec<Value>=[20,40].into_iter().enumerate().map(|(i,l)|json!({"dropListDesc":"102x600","needMap":{"saveGemUpgradeLevelSaveGem":1000,"playerLevel":l},"status":if save_claims.contains(&json!(i)){3}else if saved>=1000&&level>=l{2}else{1},"desc":""})).collect();
    let save = json!({"name":"saveGemUpgradeLevel","type":"saveGemUpgradeLevel","desc":"Gửi gem · thưởng lên cấp","resId":126,"priority":300,"start_time":-1,"end_time":-1,"reachMap":{"saveGemUpgradeLevelSaveGem":saved,"playerLevel":level},"rewards":save_rows,"needSaveGem":1000,"needVip":0,"privateClaimPeriod":"lifetime"});
    let free_claims = claims("saveGemUpgradeLevelFree", &day);
    let free = json!({"name":"saveGemUpgradeLevelFree","type":"saveGemUpgradeLevelFree","desc":"Quà gửi gem hằng ngày","resId":126,"priority":300,"start_time":start,"end_time":end,"reachMap":{"saveGemUpgradeLevelCount":i64::from(saved==1000)},"rewards":[{"dropListDesc":"119x1","needMap":{"saveGemUpgradeLevelCount":1},"status":if free_claims.contains(&json!(0)){3}else if saved==1000{2}else{1},"desc":""}],"match":"saveGemUpgradeLevel","privateClaimPeriod":day});
    let choices = ["119x2", "20001x20", "23001x20"];
    let select_claims = claims("privateSelect", "lifetime");
    let select = json!({"name":"privateSelect","type":"selectDropList","desc":"Quà tự chọn","resId":126,"priority":300,"start_time":-1,"end_time":-1,"reachMap":{"selected":i64::from(selected.is_some())},"rewards":[{"dropListDesc":choices[selected.unwrap_or(0)],"needMap":{"selected":1},"status":if select_claims.contains(&json!(0)){3}else if selected.is_some(){2}else{1},"desc":""}],"selectDropListDescs":choices,"selectDropIdxs":selected.map_or_else(Vec::new,|n|vec![n]),"privateClaimPeriod":"lifetime"});
    let map = copy["activity"]["map"]
        .as_object_mut()
        .ok_or(ActivityError::InvalidProfile)?;
    map.insert("saveGemUpgradeLevel".into(), save);
    map.insert("saveGemUpgradeLevelFree".into(), free);
    map.insert("privateSelect".into(), select);
    *player = copy;
    Ok(())
}
