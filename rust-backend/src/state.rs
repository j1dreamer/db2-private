//! Response delta encoding for the original client's merge semantics.
use serde_json::{Map, Value};

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidProfile(pub &'static str);

fn object<'a>(
    value: &'a Value,
    path: &'static str,
) -> Result<&'a Map<String, Value>, InvalidProfile> {
    value.as_object().ok_or(InvalidProfile(path))
}
fn field<'a>(map: &'a Map<String, Value>, key: &str) -> &'a Value {
    map.get(key).unwrap_or(&Value::Null)
}
// Python considers numerically equal bool, int and float values equal. Match
// this without rounding large integer balances through f64.
fn numeric(value: &Value) -> Option<(Option<num_bigint::BigInt>, Option<f64>)> {
    use num_traits::FromPrimitive;
    if let Some(value) = value.as_bool() {
        return Some((Some(num_bigint::BigInt::from(value as u8)), None));
    }
    let number = value.as_number()?;
    let text = number.to_string();
    if !text.contains(['.', 'e', 'E']) {
        return text
            .parse::<num_bigint::BigInt>()
            .ok()
            .map(|n| (Some(n), None));
    }
    let n = number.as_f64()?;
    if n.is_finite() && n.fract() == 0.0 {
        Some((num_bigint::BigInt::from_f64(n), Some(n)))
    } else {
        Some((None, Some(n)))
    }
}
fn equal(a: &Value, b: &Value) -> bool {
    if let (Some((ai, af)), Some((bi, bf))) = (numeric(a), numeric(b)) {
        return match (ai, bi, af, bf) {
            (Some(x), Some(y), _, _) => x == y,
            (_, _, Some(x), Some(y)) => x == y,
            _ => false,
        };
    }
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| equal(l, r))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| equal(value, other)))
        }
        _ => a == b,
    }
}
fn shallow(old: &Map<String, Value>, new: &Map<String, Value>) -> Map<String, Value> {
    let mut result = Map::new();
    for key in old.keys().chain(new.keys()) {
        if !equal(field(old, key), field(new, key)) {
            result.insert(key.clone(), field(new, key).clone());
        }
    }
    result
}
/// Construct the same tombstone-aware response shape as the Python server.
pub fn delta(
    before: &Value,
    after: &Value,
    route: &str,
    temp: Map<String, Value>,
) -> Result<Value, InvalidProfile> {
    let before = object(before, "before")?;
    let after = object(after, "after")?;
    let mut info = Map::new();
    info.insert("route".into(), route.into());
    info.extend(temp);
    let mut result = Map::new();
    result.insert("code".into(), 200.into());
    result.insert("_temp".into(), Value::Object(info));
    for (key, new) in after {
        let old = field(before, key);
        if key == "bag" {
            let a = object(old, "before.bag")?;
            let b = object(new, "after.bag")?;
            let old_items = object(field(a, "items"), "before.bag.items")?;
            let new_items = object(field(b, "items"), "after.bag.items")?;
            let diff = shallow(old_items, new_items);
            if !diff.is_empty() || !equal(field(a, "lastIdx"), field(b, "lastIdx")) {
                let mut bag = Map::new();
                bag.insert("items".into(), Value::Object(diff));
                bag.insert("lastIdx".into(), field(b, "lastIdx").clone());
                result.insert(key.clone(), Value::Object(bag));
            }
        } else if key == "team" {
            let a = object(old, "before.team")?;
            let b = object(new, "after.team")?;
            let roles = shallow(
                object(field(a, "roles"), "before.team.roles")?,
                object(field(b, "roles"), "after.team.roles")?,
            );
            let mut team = Map::new();
            for name in ["friendshipAttr", "titleAttr"] {
                if !equal(field(a, name), field(b, name)) {
                    team.insert(name.into(), field(b, name).clone());
                }
            }
            if !roles.is_empty() || !team.is_empty() {
                team.insert("roles".into(), Value::Object(roles));
                result.insert(key.clone(), Value::Object(team));
            }
        } else if !equal(old, new) {
            if let (Some(a), Some(b)) = (old.as_object(), new.as_object()) {
                let mut diff = shallow(a, b);
                if ["vip", "shop", "task", "activity"].contains(&key.as_str()) {
                    for (name, value) in diff.iter_mut() {
                        if let (Some(x), Some(y)) =
                            (field(a, name).as_object(), field(b, name).as_object())
                        {
                            *value = Value::Object(shallow(x, y));
                        }
                    }
                }
                result.insert(key.clone(), Value::Object(diff));
            } else {
                result.insert(key.clone(), new.clone());
            }
        }
    }
    Ok(Value::Object(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tombstones_and_nested_client_merges() {
        let before = json!({"bag":{"lastIdx":2,"items":{"1":{"kindId":42},"2":{"kindId":43}}},"team":{"roles":{"1":{"star":1}},"friendshipAttr":{"hp":2}},"task":{"daily":{"a":1,"b":2}},"gem":5});
        let after = json!({"bag":{"lastIdx":3,"items":{"2":{"kindId":43},"3":{"kindId":44}}},"team":{"roles":{},"friendshipAttr":{"hp":5}},"task":{"daily":{"b":3}},"gem":4});
        let value = delta(&before, &after, "logic.test", Map::new()).unwrap();
        assert_eq!(value["bag"]["items"]["1"], Value::Null);
        assert_eq!(value["bag"]["items"]["3"]["kindId"], 44);
        assert_eq!(value["team"]["roles"]["1"], Value::Null);
        assert_eq!(value["team"]["friendshipAttr"]["hp"], 5);
        assert_eq!(value["task"]["daily"]["a"], Value::Null);
        assert_eq!(value["task"]["daily"]["b"], 3);
        assert_eq!(value["gem"], 4);
    }
    #[test]
    fn python_numeric_equality_without_large_integer_rounding() {
        assert!(equal(&json!(1), &json!(1.0)));
        assert!(equal(&json!(true), &json!(1)));
        let large: Value = serde_json::from_str("100000000000000000001").unwrap();
        let nearby: Value = serde_json::from_str("100000000000000000000").unwrap();
        assert!(!equal(&large, &nearby));
        assert!(!equal(&large, &json!(1e20)));
        assert!(equal(&nearby, &json!(1e20)));
    }
    #[test]
    fn missing_null_and_unchanged_fields_are_omitted() {
        let before = json!({"activity":{"map":{"a":null}},"gem":5});
        let after = json!({"activity":{"map":{}},"gem":5});
        let value = delta(&before, &after, "x", Map::new()).unwrap();
        assert!(value.get("activity").is_some());
        assert_eq!(value["activity"]["map"], json!({}));
        assert!(value.get("gem").is_none());
    }
}

/// Refresh daily/weekly counters and point recovery at a supplied Unix time.
/// The caller must persist the returned profile and all action changes in one
/// SQLite transaction; no database is mutated by this function itself.
pub fn refresh_time(player: &mut Value, now_ms: i64) -> Result<bool, InvalidProfile> {
    use chrono::{Datelike, TimeZone, Utc};
    let local = Utc
        .timestamp_millis_opt(now_ms)
        .single()
        .ok_or(InvalidProfile("time"))?
        .checked_add_signed(chrono::Duration::hours(7))
        .ok_or(InvalidProfile("time"))?;
    let today = local.format("%Y-%m-%d").to_string();
    let week = local.iso_week();
    let week_key = format!("{}-{}", week.year(), week.week());
    let mut next = player.clone();
    let root = next.as_object_mut().ok_or(InvalidProfile("player"))?;
    let prior = root
        .get("privateDay")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut changed = false;
    if prior != today {
        root.insert("privateDay".into(), today.into());
        changed = true;
        if !prior.is_empty() {
            let vip = root
                .get_mut("vip")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("vip"))?;
            for key in [
                "buyActionPointTimes",
                "buySkillPointTimes",
                "buyCoinTimes",
                "buyMapType5Times",
                "shipUpgradeLevelTimes",
                "buyChallengeTimesTimes",
                "buy3v3ChallengeTimesTimes",
                "worshipStatue3v3Times",
                "tailChallengeTimesTimes",
            ] {
                vip.insert(key.into(), 0.into());
            }
            vip.insert("resetSmapTimesTimesMap".into(), Value::Object(Map::new()));
            let shop = root
                .get_mut("shop")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("shop"))?;
            shop.insert(
                "refreshTimesMap".into(),
                Value::Object((1..=14).map(|n| (n.to_string(), 0.into())).collect()),
            );
            root.get_mut("friend")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("friend"))?
                .insert("pointReceiveTimes".into(), 0.into());
            root.insert("smapTimesMap".into(), Value::Object(Map::new()));
            root.get_mut("point")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("point"))?
                .insert("dailyNormalUseGemTimes".into(), 0.into());
            let task = root
                .get_mut("task")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("task"))?;
            task.insert("dailyActivePoint".into(), 0.into());
            task.get_mut("receivedPointMap")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("task.receivedPointMap"))?
                .insert("daily".into(), Value::Object(Map::new()));
            for key in ["arena", "arena3v3"] {
                let map = root
                    .get_mut(key)
                    .and_then(Value::as_object_mut)
                    .ok_or(InvalidProfile("arena"))?;
                map.insert("remainingChallengeTimes".into(), 5.into());
                map.insert("maxChallengeTimes".into(), 5.into());
            }
            for key in ["worshipStatue3v3Map", "adViewTimeMap", "privateLocalBoosts"] {
                root.insert(key.into(), Value::Object(Map::new()));
            }
        }
    }
    let prior_week = root
        .get("privateTaskWeek")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if prior_week != week_key {
        if !prior_week.is_empty() {
            let task = root
                .get_mut("task")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("task"))?;
            task.insert("weeklyActivePoint".into(), 0.into());
            task.get_mut("receivedPointMap")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("task.receivedPointMap"))?
                .insert("weekly".into(), Value::Object(Map::new()));
        }
        root.insert("privateTaskWeek".into(), week_key.into());
        changed = true;
    }
    for key in ["actionPoint", "skillPoint"] {
        let maximum = root
            .get("timesMaxMap")
            .and_then(|v| v.get(key))
            .and_then(Value::as_i64)
            .ok_or(InvalidProfile("timesMaxMap"))?;
        let current = root
            .get(key)
            .and_then(Value::as_i64)
            .ok_or(InvalidProfile("points"))?;
        let next_time = root
            .get("nextRecoverTimeMap")
            .and_then(|v| v.get(key))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let mut updated_time = None;
        if current >= maximum {
            if next_time != 0 {
                updated_time = Some(0);
            }
        } else if next_time == 0 {
            updated_time = Some(now_ms.checked_add(300000).ok_or(InvalidProfile("time"))?);
        } else if now_ms >= next_time {
            let amount = 1 + (now_ms - next_time) / 300000;
            let new_value = maximum.min(current.saturating_add(amount));
            root.insert(key.into(), new_value.into());
            updated_time = Some(if new_value >= maximum {
                0
            } else {
                next_time.saturating_add(amount.saturating_mul(300000))
            });
        }
        if let Some(value) = updated_time {
            root.get_mut("nextRecoverTimeMap")
                .and_then(Value::as_object_mut)
                .ok_or(InvalidProfile("nextRecoverTimeMap"))?
                .insert(key.into(), value.into());
            changed = true;
        }
    }
    *player = next;
    Ok(changed)
}

#[cfg(test)]
mod time_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn daily_reset_and_regeneration_are_idempotent() {
        let now = 1_767_225_600_000i64;
        let mut p = json!({"privateDay":"2000-01-01","privateTaskWeek":"2000-1","vip":{},"shop":{},"friend":{},"point":{},"task":{"receivedPointMap":{"daily":{"x":1},"weekly":{"y":1}},"dailyActivePoint":10,"weeklyActivePoint":20},"arena":{},"arena3v3":{},"actionPoint":1,"skillPoint":10,"timesMaxMap":{"actionPoint":10,"skillPoint":10},"nextRecoverTimeMap":{"actionPoint":now-300000,"skillPoint":0}});
        assert!(refresh_time(&mut p, now).unwrap());
        assert_eq!(p["actionPoint"], 3);
        assert_eq!(p["task"]["weeklyActivePoint"], 0);
        assert_eq!(p["arena"]["remainingChallengeTimes"], 5);
        assert!(!refresh_time(&mut p, now).unwrap());
    }
}
