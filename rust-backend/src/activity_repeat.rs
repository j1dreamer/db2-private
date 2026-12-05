//! DTO generation for the existing recurring-reward activity.
//! This does not yet implement the full activity refresh or expose an RPC.
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ActivityError {
    InvalidProfile,
    Overflow,
}

pub fn refresh(player: &mut Value, now_ms: i64) -> Result<(), ActivityError> {
    let mut copy = player.clone();
    let purchases = copy["buyGoodsTimesMap"]
        .as_object()
        .ok_or(ActivityError::InvalidProfile)?;
    let purchased = |id: &str| -> Result<i64, ActivityError> {
        Ok(i64::from(
            purchases
                .get(id)
                .map_or(Some(0), Value::as_i64)
                .ok_or(ActivityError::InvalidProfile)?
                > 0,
        ))
    };
    let bought_1 = purchased("1")?;
    let bought_2 = purchased("2")?;
    let repeat = copy["privateActivities"]["daily"]["repeat"]
        .as_object()
        .ok_or(ActivityError::InvalidProfile)?;
    let deadline = |id: &str| -> Result<i64, ActivityError> {
        repeat
            .get(id)
            .map_or(Some(0), Value::as_i64)
            .ok_or(ActivityError::InvalidProfile)
    };
    let deadline_1 = deadline("0")?;
    let deadline_2 = deadline("1")?;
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
    let entry = |desc: &str, bought: i64, item: &str, until: i64| json!({"dropListDesc":desc,"needMap":{item:1,"nextReceiveWaitTime":until},"status":if bought >= 1 && now_ms >= until {2} else {1},"desc":""});
    let dto = json!({"name":"endless_reward","type":"repeatReceive","desc":"Quà nhận định kỳ","resId":126,"priority":300,"start_time":start,"end_time":end,"reachMap":{"buyGoods_1":bought_1,"buyGoods_2":bought_2,"nextReceiveWaitTime":now_ms},"rewards":[entry("101x10000",bought_1,"buyGoods_1",deadline_1),entry("102x25",bought_2,"buyGoods_2",deadline_2)]});
    let map = copy["activity"]["map"]
        .as_object_mut()
        .ok_or(ActivityError::InvalidProfile)?;
    map.insert("endless_reward".into(), dto);
    *player = copy;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_state_or_overflow_does_not_modify_player() {
        let mut player = json!({"buyGoodsTimesMap":{},"privateActivities":{"daily":{"repeat":{}}},"activity":{"map":{}}});
        let before = player.clone();
        assert!(refresh(&mut player, i64::MAX).is_err());
        assert_eq!(player, before);
        player["privateActivities"]["daily"]["repeat"]["0"] = json!("bad");
        let before = player.clone();
        assert!(refresh(&mut player, 1_800_000_000_000).is_err());
        assert_eq!(player, before);
    }
}
