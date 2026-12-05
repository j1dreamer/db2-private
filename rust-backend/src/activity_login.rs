//! Base seven-day login event. Apply live-ops overrides separately.
use chrono::{Datelike, Duration, TimeZone, Utc};
use serde_json::{json, Value};

#[derive(Debug)]
pub enum LoginError {
    InvalidProfile,
    Overflow,
}

pub fn refresh(player: &mut Value, now: i64) -> Result<(), LoginError> {
    let mut copy = player.clone();
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(LoginError::Overflow)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(LoginError::Overflow)?;
    let day_start = now
        .checked_add(25_200_000)
        .ok_or(LoginError::Overflow)?
        .div_euclid(86_400_000)
        .checked_mul(86_400_000)
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(LoginError::Overflow)?;
    let start = day_start
        .checked_sub((local.weekday().num_days_from_monday() as i64) * 86_400_000)
        .ok_or(LoginError::Overflow)?;
    let end = start
        .checked_add(7 * 86_400_000)
        .ok_or(LoginError::Overflow)?;
    let weekly = &copy["privateActivities"]["weekly"];
    let week = weekly["week"]
        .as_str()
        .ok_or(LoginError::InvalidProfile)?
        .to_owned();
    let days = weekly["loginDays"]
        .as_array()
        .ok_or(LoginError::InvalidProfile)?
        .len() as i64;
    let filled = weekly["filled"]
        .as_i64()
        .ok_or(LoginError::InvalidProfile)?;
    let progress = days.checked_add(filled).ok_or(LoginError::Overflow)?.min(7);
    let purchases = copy["buyGoodsTimesMap"]
        .as_object()
        .ok_or(LoginError::InvalidProfile)?;
    let paid = i64::from(
        purchases
            .get("1")
            .map_or(Some(0), Value::as_i64)
            .ok_or(LoginError::InvalidProfile)?
            > 0,
    );
    let claimed = copy["privateActivities"]["claims"]["privateLogin"][&week]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut rewards = Vec::new();
    for index in 0..14 {
        let target = index % 7 + 1;
        let advanced = index >= 7;
        let need = if advanced {
            json!({"loginDays2":target,"buyGoods_1":1})
        } else {
            json!({"loginDays2":target})
        };
        let status = if claimed.contains(&json!(index)) {
            3
        } else if progress >= target && (!advanced || paid == 1) {
            2
        } else {
            1
        };
        let mut row = json!({"dropListDesc":if advanced {"95x1"} else {"94x1"},"needMap":need,"status":status,"desc":""});
        if advanced {
            row["isAdvanced"] = json!(true);
        }
        rewards.push(row);
    }
    let panel = json!({"name":"privateLogin","type":"loginTopUp","desc":"Đăng nhập 7 ngày","resId":126,"priority":300,"start_time":start,"end_time":end,"reachMap":{"loginDays2":progress,"buyGoods_1":paid},"rewards":rewards,"isUnlockMore":true,"privateClaimPeriod":week});
    copy["activity"]["map"]
        .as_object_mut()
        .ok_or(LoginError::InvalidProfile)?
        .insert("privateLogin".into(), panel);
    *player = copy;
    Ok(())
}
