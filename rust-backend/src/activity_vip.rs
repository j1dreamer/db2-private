//! Base lifetime VIP rewards, before web-configured overrides.
use serde_json::{json, Value};

#[derive(Debug)]
pub enum VipError {
    InvalidProfile,
}

pub fn refresh(player: &mut Value) -> Result<(), VipError> {
    let mut copy = player.clone();
    let level = copy["vip"]["level"]
        .as_i64()
        .ok_or(VipError::InvalidProfile)?;
    let claimed = copy["privateActivities"]["claims"]["upgradeVip"]["lifetime"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let rows: Vec<Value> = (1..=16).map(|i| json!({"dropListDesc":format!("119x1,112x{}",i*10),"needMap":{"vipLevel":i},"status":if claimed.contains(&json!(i-1)){3}else if level>=i{2}else{1},"desc":""})).collect();
    let panel = json!({"name":"upgradeVip","type":"upgradeVip","desc":"Quà cấp VIP","resId":126,"priority":300,"start_time":-1,"end_time":-1,"reachMap":{"vipLevel":level},"rewards":rows,"privateClaimPeriod":"lifetime"});
    copy["activity"]["map"]
        .as_object_mut()
        .ok_or(VipError::InvalidProfile)?
        .insert("upgradeVip".into(), panel);
    *player = copy;
    Ok(())
}
