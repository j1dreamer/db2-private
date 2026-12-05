//! Deterministic SP wish pity selection. Payment and panel routing are separate.
use serde_json::Value;

#[derive(Debug)]
pub enum WishError {
    Invalid,
    Overflow,
}

/// Pity draws return the first reward without consuming randomness.
pub fn simulate(
    pool: &[Value],
    mut luck: i64,
    mut times: i64,
    count: i64,
    max_luck: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<(Vec<Value>, i64, i64), WishError> {
    if pool.is_empty() || luck < 0 || times < 0 || count <= 0 || !(2..=1000).contains(&max_luck) {
        return Err(WishError::Invalid);
    }
    let featured = pool[0]["entityId"].as_i64().ok_or(WishError::Invalid)?;
    let total = pool
        .iter()
        .try_fold(0u64, |n, r| n.checked_add(r["weight"].as_u64()?))
        .filter(|v| *v > 0)
        .ok_or(WishError::Invalid)?;
    let mut awards = Vec::new();
    for _ in 0..count {
        let mut row = if luck >= max_luck - 1 {
            pool[0].clone()
        } else {
            let mut value = below(total);
            if value >= total {
                return Err(WishError::Invalid);
            }
            let mut selected = None;
            for item in pool {
                let weight = item["weight"].as_u64().ok_or(WishError::Invalid)?;
                if value < weight {
                    selected = Some(item.clone());
                    break;
                }
                value -= weight;
            }
            selected.ok_or(WishError::Invalid)?
        };
        row.as_object_mut()
            .ok_or(WishError::Invalid)?
            .remove("weight");
        if row["entityId"].as_i64().ok_or(WishError::Invalid)? == featured {
            luck = 0
        } else {
            luck = luck.checked_add(1).ok_or(WishError::Overflow)?
        }
        times = times.checked_add(1).ok_or(WishError::Overflow)?;
        awards.push(row);
    }
    Ok((awards, luck, times))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn pity_draws_match_python() {
        let rows: Value =
            serde_json::from_str(include_str!("../tests/fixtures/sp_draw_python.json")).unwrap();
        for row in rows.as_array().unwrap() {
            let mut nums = row["randoms"].as_array().unwrap().iter();
            let (awards, luck, times) = simulate(
                row["pool"].as_array().unwrap(),
                row["luck"].as_i64().unwrap(),
                row["times"].as_i64().unwrap(),
                row["count"].as_i64().unwrap(),
                row["maximum"].as_i64().unwrap(),
                &mut |_| nums.next().unwrap().as_u64().unwrap(),
            )
            .unwrap();
            assert_eq!(json!(awards), row["awards"]);
            assert_eq!(luck, row["afterLuck"]);
            assert_eq!(times, row["afterTimes"]);
        }
    }
    #[test]
    fn invalid_rng_and_weight_overflow_are_rejected() {
        assert!(simulate(&[json!({"entityId":1,"weight":1})], 0, 0, 1, 3, &mut |n| n).is_err());
        assert!(simulate(
            &[
                json!({"entityId":1,"weight":u64::MAX}),
                json!({"entityId":2,"weight":1})
            ],
            0,
            0,
            1,
            3,
            &mut |_| 0
        )
        .is_err());
    }
}

/// Apply a complete SP draw on a cloned profile. Banner refresh is responsible
/// for preparing the panel and its per-banner counters before calling this.
pub fn execute(
    player: &mut Value,
    rewards: &crate::rewards::Rewards,
    banner: Option<&Value>,
    args: &serde_json::Map<String, Value>,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, WishError> {
    use chrono::{Duration, TimeZone, Utc};
    use num_bigint::BigInt;
    use serde_json::json;
    if args.get("activityName").and_then(Value::as_str) != Some("privateSpWish") {
        return Err(WishError::Invalid);
    }
    let count = args
        .get("times")
        .and_then(Value::as_i64)
        .filter(|v| [1, 10, 100].contains(v))
        .ok_or(WishError::Invalid)?;
    let mut p = player.clone();
    let panel = &p["activity"]["map"]["privateSpWish"];
    let max = panel["maxLuck"].as_i64().ok_or(WishError::Invalid)?;
    let cost = panel["costGem"]
        .as_i64()
        .filter(|v| *v > 0)
        .ok_or(WishError::Invalid)?;
    let limit = panel["costGemMaxTiems"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or(WishError::Invalid)?;
    let (ticket, pool, mut counter, mut daily) = if let Some(b) = banner {
        let id = b["id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(WishError::Invalid)?;
        let day = Utc
            .timestamp_millis_opt(now)
            .single()
            .ok_or(WishError::Invalid)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(WishError::Overflow)?
            .format("%Y-%m-%d")
            .to_string();
        let campaigns = p["privateActivities"]
            .as_object_mut()
            .ok_or(WishError::Invalid)?
            .entry("spCampaigns")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(WishError::Invalid)?;
        let state=campaigns.entry(id).or_insert_with(||json!({"days":[],"luck":0,"times":0,"gemDay":"","gemTimes":0,"claims":{},"offers":{},"credit":0}));
        let days = state["days"].as_array_mut().ok_or(WishError::Invalid)?;
        if !days.contains(&json!(day)) {
            days.push(json!(day));
        }
        if state["gemDay"] != day {
            state["gemDay"] = json!(day);
            state["gemTimes"] = json!(0);
        }
        (
            b["ticketId"]
                .as_i64()
                .filter(|v| *v > 0)
                .ok_or(WishError::Invalid)?,
            b["pool"]
                .as_array()
                .cloned()
                .filter(|v| !v.is_empty())
                .ok_or(WishError::Invalid)?,
            state.clone(),
            Value::Null,
        )
    } else {
        let mut pool = vec![json!({"entityId":105504,"count":1,"extra":{"star":3},"weight":5})];
        pool.extend(
            [
                (20001, 20, 25),
                (23001, 20, 25),
                (119, 1, 20),
                (120, 1, 10),
                (21001, 5, 15),
            ]
            .into_iter()
            .map(|(id, n, w)| json!({"entityId":id,"count":n,"extra":{},"weight":w})),
        );
        (
            11,
            pool,
            p["privateActivities"]["weekly"].clone(),
            p["privateActivities"]["daily"].clone(),
        )
    };
    let (luck_key, times_key, gem_key) = if banner.is_some() {
        ("luck", "times", "gemTimes")
    } else {
        ("spLuck", "spTimes", "spGem")
    };
    let available =
        crate::inventory::stack_count(&p, ticket, now).map_err(|_| WishError::Invalid)?;
    if available >= BigInt::from(count) {
        crate::inventory::consume(&mut p, ticket, count, now).map_err(|_| WishError::Invalid)?;
    } else {
        let target = if banner.is_some() {
            &mut counter
        } else {
            &mut daily
        };
        let spent = target[gem_key]
            .as_i64()
            .filter(|v| *v >= 0)
            .ok_or(WishError::Invalid)?;
        let next = spent.checked_add(count).ok_or(WishError::Overflow)?;
        if next > limit {
            return Err(WishError::Invalid);
        }
        crate::inventory::consume(
            &mut p,
            102,
            cost.checked_mul(count).ok_or(WishError::Overflow)?,
            now,
        )
        .map_err(|_| WishError::Invalid)?;
        target[gem_key] = json!(next);
    }
    let (awards, luck, total) = simulate(
        &pool,
        counter[luck_key].as_i64().ok_or(WishError::Invalid)?,
        counter[times_key].as_i64().ok_or(WishError::Invalid)?,
        count,
        max,
        below,
    )?;
    counter[luck_key] = json!(luck);
    counter[times_key] = json!(total);
    if let Some(b) = banner {
        p["privateActivities"]["spCampaigns"][b["id"].as_str().ok_or(WishError::Invalid)?] =
            counter;
    } else {
        p["privateActivities"]["weekly"] = counter;
        p["privateActivities"]["daily"] = daily;
    }
    let counts = rewards
        .grant(&mut p, &awards, now)
        .map_err(|_| WishError::Invalid)?;
    *player = p;
    Ok(json!({"dropList":awards,"entityCountMap":counts}))
}
#[cfg(test)]
mod payment_tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;
    #[test]
    fn ticket_fallback_and_daily_limit_are_atomic() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tables");
        let rewards = crate::rewards::Rewards::load(&root).unwrap();
        let banner = json!({"id":"test","ticketId":11,"pool":[{"entityId":61001,"count":2,"extra":{},"weight":1}]});
        let mut p = json!({"gem":1000,"costGem":0,"bag":{"lastIdx":1,"items":{"1":{"idx":1,"kindId":11,"count":1}}},"privateActivities":{"spCampaigns":{}},"activity":{"map":{"privateSpWish":{"maxLuck":3,"costGem":10,"costGemMaxTiems":10}}}});
        let args = json!({"activityName":"privateSpWish","times":10});
        let result = execute(
            &mut p,
            &rewards,
            Some(&banner),
            args.as_object().unwrap(),
            1700000000000,
            &mut |_| 0,
        )
        .unwrap();
        assert_eq!(p["gem"], 900);
        assert_eq!(p["bag"]["items"]["1"]["count"], 1);
        assert_eq!(result["entityCountMap"]["61001"], 20);
        assert_eq!(
            p["privateActivities"]["spCampaigns"]["test"]["gemTimes"],
            10
        );
        let before = p.clone();
        assert!(execute(
            &mut p,
            &rewards,
            Some(&banner),
            args.as_object().unwrap(),
            1700000000000,
            &mut |_| 0
        )
        .is_err());
        assert_eq!(p, before);
    }
    #[test]
    fn ticket_payment_and_failed_reward_preserve_balances() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tables");
        let rewards = crate::rewards::Rewards::load(&root).unwrap();
        let mut banner = json!({"id":"test","ticketId":11,"pool":[{"entityId":61001,"count":2,"extra":{},"weight":1}]});
        let mut p = json!({"gem":1000,"costGem":0,"bag":{"lastIdx":1,"items":{"1":{"idx":1,"kindId":11,"count":2}}},"privateActivities":{"spCampaigns":{}},"activity":{"map":{"privateSpWish":{"maxLuck":3,"costGem":10,"costGemMaxTiems":10}}}});
        let args = json!({"activityName":"privateSpWish","times":1});
        execute(
            &mut p,
            &rewards,
            Some(&banner),
            args.as_object().unwrap(),
            1700000000000,
            &mut |_| 0,
        )
        .unwrap();
        assert_eq!(p["gem"], 1000);
        assert_eq!(p["bag"]["items"]["1"]["count"], 1);
        assert_eq!(p["privateActivities"]["spCampaigns"]["test"]["gemTimes"], 0);
        banner["pool"][0]["entityId"] = json!(99999999);
        let before = p.clone();
        assert!(execute(
            &mut p,
            &rewards,
            Some(&banner),
            args.as_object().unwrap(),
            1700000000000,
            &mut |_| 0
        )
        .is_err());
        assert_eq!(p, before);
    }
}
