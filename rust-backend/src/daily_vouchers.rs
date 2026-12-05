//! Daily and pass vouchers, using the existing UTC+7 day and inventory rules.
use crate::inventory_grant::{self, Entities, GrantError};
use serde_json::{json, Value};

/// Returns the amount issued. All grants are atomic even when called outside a database transaction.
pub fn refresh(entities: &Entities, player: &mut Value, now_ms: i64) -> Result<i64, GrantError> {
    let mut copy = player.clone();
    let day = copy["privateDay"]
        .as_str()
        .ok_or(GrantError::InvalidProfile)?
        .to_owned();
    let mut total = 0;
    if copy["privateDailyVoucherDay"].as_str() != Some(&day) {
        inventory_grant::insert(entities, &mut copy, 1, 20_000, &json!({}), now_ms)?;
        copy["privateDailyVoucherDay"] = json!(day);
        total += 20_000;
    }
    let until = copy
        .get("privateVoucherPassUntil")
        .map_or(Some(0.0), Value::as_f64)
        .ok_or(GrantError::InvalidProfile)?;
    if until > now_ms as f64 / 1000.0 && copy["privateVoucherPassDay"].as_str() != Some(&day) {
        inventory_grant::insert(entities, &mut copy, 1, 30_000, &json!({}), now_ms)?;
        copy["privateVoucherPassDay"] = json!(day);
        total += 30_000;
    }
    *player = copy;
    Ok(total)
}
