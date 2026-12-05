//! Transactional redemption of existing server gift codes.
use crate::{daily_vouchers, rewards::Rewards, storage::WriteError};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

pub fn redeem(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now_ms: i64,
) -> Result<Value, WriteError> {
    let code = args
        .get("giftCode")
        .and_then(Value::as_str)
        .ok_or(WriteError::Rejected)?;
    let player_id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    let row: Option<(i64, i64, i64)> = tx
        .query_row(
            "SELECT gem,expires,max_uses FROM giftcodes WHERE code=?1",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (gem, expires, max_uses) = row.ok_or(WriteError::Rejected)?;
    if gem < 0 || (expires as i128) * 1000 < now_ms as i128 || max_uses <= 0 {
        return Err(WriteError::Rejected);
    }
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("giftcode:{code}")],
            |r| r.get(0),
        )
        .optional()?;
    let config: Value = match raw {
        Some(raw) => serde_json::from_str(&raw)?,
        None => json!({}),
    };
    if config["enabled"] == false {
        return Err(WriteError::Rejected);
    }
    let uses: i64 = tx.query_row(
        "SELECT count(*) FROM redemptions WHERE code=?1",
        [code],
        |r| r.get(0),
    )?;
    if uses >= max_uses {
        return Err(WriteError::Rejected);
    }
    tx.execute(
        "INSERT INTO redemptions(code,player) VALUES(?1,?2)",
        params![code, player_id],
    )?;
    let mut items = config
        .get("rewards")
        .map_or(Some(Vec::new()), |v| v.as_array().cloned())
        .ok_or(WriteError::Rejected)?;
    if gem > 0 {
        items.insert(0, json!({"entityId":102,"count":gem,"extra":{}}));
    }
    let mut counts = rewards
        .grant(player, &items, now_ms)
        .map_err(|_| WriteError::Rejected)?
        .as_object()
        .cloned()
        .ok_or(WriteError::Rejected)?;
    let days = config
        .get("passDays")
        .map_or(Some(0), Value::as_i64)
        .filter(|v| (0..=3650).contains(v))
        .ok_or(WriteError::Rejected)?;
    if days > 0 {
        let now = now_ms.div_euclid(1000);
        let midnight = (now + 25_200).div_euclid(86_400) * 86_400 - 25_200;
        let old_until = player
            .get("privateVoucherPassUntil")
            .map_or(Some(0.0), Value::as_f64)
            .ok_or(WriteError::Rejected)?;
        let until = (midnight as f64).max(old_until) + (days * 86_400) as f64;
        if !until.is_finite() {
            return Err(WriteError::Rejected);
        }
        player["privateVoucherPassUntil"] = json!(until);
        let issued = daily_vouchers::refresh(&rewards.entities, player, now_ms)
            .map_err(|_| WriteError::Rejected)?;
        if issued > 0 {
            let old = counts
                .get("1")
                .map_or(Some(0), Value::as_i64)
                .ok_or(WriteError::Rejected)?;
            counts.insert(
                "1".into(),
                json!(old.checked_add(issued).ok_or(WriteError::Rejected)?),
            );
        }
    }
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'redeem',?2)",
        params![
            now_ms.div_euclid(1000),
            json!({"player":player_id,"code":code,"gem":gem}).to_string()
        ],
    )?;
    Ok(Value::Object(counts))
}
