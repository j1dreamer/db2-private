//! Deterministic Dreamland board movement. Inventory and RNG are supplied by
//! the caller, so this can be compared with the existing server step by step.
use crate::drops;
use serde_json::{json, Map, Value};
#[derive(Debug)]
pub enum DreamError {
    Invalid,
    Overflow,
}

/// Mutate the weekly Dreamland state only after the entire move is valid.
/// `below` must supply an unbiased value in 0..upper.
pub fn roll(
    weekly: &mut Value,
    board: &Value,
    args: &Map<String, Value>,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<(Vec<Value>, Value), DreamError> {
    let mut copy = weekly.clone();
    let dream = copy["dream"].as_object_mut().ok_or(DreamError::Invalid)?;
    let old = dream
        .get("curPos")
        .and_then(Value::as_i64)
        .filter(|p| (0..=58).contains(p))
        .ok_or(DreamError::Invalid)?;
    let gold = args.get("diyPoint").is_some_and(|v| !v.is_null());
    let raw = if gold {
        args["diyPoint"]
            .as_i64()
            .filter(|v| (1..=6).contains(v))
            .ok_or(DreamError::Invalid)?
    } else {
        let n = below(6);
        if n >= 6 {
            return Err(DreamError::Invalid);
        }
        n as i64 + 1
    };
    let saved_multiplier = dream
        .remove("multiple")
        .map_or(Some(1), |v| v.as_i64())
        .filter(|v| *v > 0)
        .ok_or(DreamError::Invalid)?;
    let multiplier = if gold { 1 } else { saved_multiplier };
    let point = raw.checked_mul(multiplier).ok_or(DreamError::Overflow)?;
    let target = old.checked_add(point).ok_or(DreamError::Overflow)?;
    let mut pos = (target - 1).rem_euclid(58) + 1;
    let skip = dream
        .remove("skip")
        .map_or(Some(false), |v| v.as_bool())
        .ok_or(DreamError::Invalid)?;
    let triple = dream
        .remove("triple")
        .map_or(Some(1), |v| v.as_i64())
        .filter(|v| *v > 0)
        .ok_or(DreamError::Invalid)?;
    let mut event = 0;
    let mut awards = Vec::new();
    if !skip {
        if target > 58 {
            awards
                .extend(drops::description(&board["fillReward"]).map_err(|_| DreamError::Invalid)?);
        }
        let tile = board["rewardMap"]
            .get(pos.to_string())
            .ok_or(DreamError::Invalid)?;
        if tile == "event" {
            let n = below(6);
            if n >= 6 {
                return Err(DreamError::Invalid);
            }
            event = n as i64 + 1;
            match event {
                1 => {
                    dream.insert("triple".into(), json!(3));
                }
                2 => awards
                    .extend(drops::description(&json!("95x1")).map_err(|_| DreamError::Invalid)?),
                3 => awards
                    .extend(drops::description(&json!("94x1")).map_err(|_| DreamError::Invalid)?),
                4 => {
                    dream.insert("multiple".into(), json!(2));
                }
                5 => pos = (pos - 5).max(1),
                6 => {
                    dream.insert("skip".into(), json!(true));
                }
                _ => unreachable!(),
            }
            if triple > 1 {
                dream.insert("triple".into(), json!(triple));
            }
        } else {
            for mut row in drops::description(tile).map_err(|_| DreamError::Invalid)? {
                let count = row["count"]
                    .as_i64()
                    .ok_or(DreamError::Invalid)?
                    .checked_mul(triple)
                    .ok_or(DreamError::Overflow)?;
                row["count"] = json!(count);
                awards.push(row);
            }
        }
    }
    dream.insert("curPos".into(), json!(pos));
    let logs = dream
        .get_mut("logs")
        .and_then(Value::as_array_mut)
        .ok_or(DreamError::Invalid)?;
    for row in &awards {
        let id = row["entityId"].as_i64().ok_or(DreamError::Invalid)?;
        let count = row["count"].as_i64().ok_or(DreamError::Invalid)?;
        logs.push(
            json!({"time":now,"dropDesc":format!("{id}x{count}"),"isFill":id==93&&count==100}),
        );
    }
    if logs.len() > 100 {
        logs.drain(..logs.len() - 100);
    }
    let times = copy["dreamTimes"]
        .as_i64()
        .ok_or(DreamError::Invalid)?
        .checked_add(1)
        .ok_or(DreamError::Overflow)?;
    copy["dreamTimes"] = json!(times);
    let temp = json!({"point":raw,"event":event,"authoritativePos":pos,"fromPos":old,"stepMultiplier":point/raw,"skipReward":skip});
    *weekly = copy;
    Ok((awards, temp))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_matches_python_for_event_lap_and_multipliers() {
        let rows: Value =
            serde_json::from_str(include_str!("../tests/fixtures/dream_steps_python.json"))
                .unwrap();
        for row in rows.as_array().unwrap() {
            let mut weekly = json!({"dream":row["before"],"dreamTimes":7});
            let mut nums = row["randoms"].as_array().unwrap().iter();
            let (awards, temp) = roll(
                &mut weekly,
                &row["board"],
                row["args"].as_object().unwrap(),
                1700000000000,
                &mut |_| nums.next().unwrap().as_u64().unwrap(),
            )
            .unwrap();
            assert_eq!(json!(awards), row["awards"], "{}", row["name"]);
            assert_eq!(temp, row["temp"], "{}", row["name"]);
            assert_eq!(weekly["dream"], row["dream"], "{}", row["name"]);
            assert_eq!(weekly["dreamTimes"], row["dreamTimes"]);
        }
    }
    #[test]
    fn invalid_tile_does_not_mutate_state() {
        let mut weekly = json!({"dream":{"curPos":0,"logs":[],"triple":3},"dreamTimes":4});
        let original = weekly.clone();
        assert!(roll(
            &mut weekly,
            &json!({"rewardMap":{}}),
            json!({"diyPoint":1}).as_object().unwrap(),
            0,
            &mut |_| 0
        )
        .is_err());
        assert_eq!(weekly, original);
    }
}
