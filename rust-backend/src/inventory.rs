//! Exact, atomic deductions from the existing JSON player representation.
//! Database transaction handling and game routes are still unimplemented.
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use serde_json::{Number, Value};
use std::str::FromStr;

#[derive(Debug, PartialEq, Eq)]
pub enum InventoryError {
    InvalidAmount,
    InvalidProfile,
    InsufficientCoin,
    InsufficientGem,
    InsufficientItems,
}
fn integer(value: Option<&Value>) -> Result<BigInt, InventoryError> {
    let number = value
        .and_then(Value::as_number)
        .ok_or(InventoryError::InvalidProfile)?;
    BigInt::from_str(&number.to_string()).map_err(|_| InventoryError::InvalidProfile)
}
fn number(value: &BigInt) -> Result<Value, InventoryError> {
    Ok(Value::Number(
        Number::from_str(&value.to_string()).map_err(|_| InventoryError::InvalidProfile)?,
    ))
}
fn active(item: &Value, now_ms: i64) -> Result<bool, InventoryError> {
    match item.get("expireTime") {
        None | Some(Value::Null) => Ok(true),
        Some(value) => {
            let expire = integer(Some(value))?;
            Ok(expire.is_zero() || expire >= BigInt::from(now_ms))
        }
    }
}
pub fn stack_count(player: &Value, kind: i64, now_ms: i64) -> Result<BigInt, InventoryError> {
    let items = player
        .get("bag")
        .and_then(|v| v.get("items"))
        .and_then(Value::as_object)
        .ok_or(InventoryError::InvalidProfile)?;
    let mut total = BigInt::zero();
    for item in items.values() {
        if integer(item.get("kindId"))? == BigInt::from(kind) && active(item, now_ms)? {
            total += integer(item.get("count"))?;
        }
    }
    Ok(total)
}
/// Only commits a deduction once the entire operation has been validated.
pub fn consume(
    player: &mut Value,
    kind: i64,
    count: i64,
    now_ms: i64,
) -> Result<(), InventoryError> {
    if !(0..=1_000_000_000).contains(&count) {
        return Err(InventoryError::InvalidAmount);
    }
    if count == 0 {
        return Ok(());
    }
    let amount = BigInt::from(count);
    if kind == 101 || kind == 102 {
        let key = if kind == 101 { "coin" } else { "gem" };
        let balance = integer(player.get(key))?;
        if balance < amount {
            return Err(if kind == 101 {
                InventoryError::InsufficientCoin
            } else {
                InventoryError::InsufficientGem
            });
        }
        let next_balance = number(&(balance - &amount))?;
        let next_spent = if kind == 102 {
            Some(number(&(integer(player.get("costGem"))? + &amount))?)
        } else {
            None
        };
        let root = player
            .as_object_mut()
            .ok_or(InventoryError::InvalidProfile)?;
        root.insert(key.into(), next_balance);
        if let Some(spent) = next_spent {
            root.insert("costGem".into(), spent);
        }
        return Ok(());
    }
    let items = player
        .get("bag")
        .and_then(|v| v.get("items"))
        .and_then(Value::as_object)
        .ok_or(InventoryError::InvalidProfile)?;
    let mut remaining = amount;
    let mut plan = Vec::new();
    for (key, item) in items {
        if integer(item.get("kindId"))? != BigInt::from(kind) || !active(item, now_ms)? {
            continue;
        }
        let current = integer(item.get("count"))?;
        if current.is_negative() {
            return Err(InventoryError::InvalidProfile);
        }
        let take = std::cmp::min(remaining.clone(), current.clone());
        let left = current - take.clone();
        if !take.is_zero() {
            plan.push((
                key.clone(),
                if left.is_zero() {
                    None
                } else {
                    Some(number(&left)?)
                },
            ));
            remaining -= take;
        }
        if remaining.is_zero() {
            break;
        }
    }
    if !remaining.is_zero() {
        return Err(InventoryError::InsufficientItems);
    }
    let items = player
        .get_mut("bag")
        .and_then(|v| v.get_mut("items"))
        .and_then(Value::as_object_mut)
        .ok_or(InventoryError::InvalidProfile)?;
    for (key, left) in plan {
        if let Some(count) = left {
            items
                .get_mut(&key)
                .and_then(Value::as_object_mut)
                .ok_or(InventoryError::InvalidProfile)?
                .insert("count".into(), count);
        } else {
            items.shift_remove(&key);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn expired_items_and_failed_deductions_are_atomic() {
        let mut p = json!({"bag":{"items":{"1":{"kindId":120,"count":4,"expireTime":99},"2":{"kindId":120,"count":3},"3":{"kindId":120,"count":5,"expireTime":100}}}});
        assert_eq!(stack_count(&p, 120, 100).unwrap(), BigInt::from(8));
        let original = p.clone();
        assert_eq!(
            consume(&mut p, 120, 9, 100),
            Err(InventoryError::InsufficientItems)
        );
        assert_eq!(p, original);
        consume(&mut p, 120, 5, 100).unwrap();
        assert!(p["bag"]["items"].get("2").is_none());
        assert_eq!(p["bag"]["items"]["3"]["count"], 3);
        assert_eq!(p["bag"]["items"]["1"]["count"], 4);
    }
    #[test]
    fn wallet_preserves_big_integers_and_spend_ledger() {
        let mut p: Value = serde_json::from_str(
            r#"{"coin":999999999999999999999,"gem":10,"costGem":999999999999999999999}"#,
        )
        .unwrap();
        consume(&mut p, 101, 1, 0).unwrap();
        consume(&mut p, 102, 3, 0).unwrap();
        assert_eq!(p["coin"].to_string(), "999999999999999999998");
        assert_eq!(p["costGem"].to_string(), "1000000000000000000002");
        let original = p.clone();
        assert_eq!(
            consume(&mut p, 102, 8, 0),
            Err(InventoryError::InsufficientGem)
        );
        assert_eq!(p, original);
    }
}
