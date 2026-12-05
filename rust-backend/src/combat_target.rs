//! Recovered combat-area target selection, preserving JavaScript entity order.
use crate::combat_formula::{self, Point};
use serde_json::Value;
#[derive(Debug)]
pub enum TargetError {
    Invalid,
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
pub(crate) fn ordered(map: &serde_json::Map<String, Value>) -> Vec<&Value> {
    let mut indexed = Vec::new();
    let mut other = Vec::new();
    for (k, v) in map {
        let parsed = k
            .parse::<u32>()
            .ok()
            .filter(|n| *n != u32::MAX && n.to_string() == *k);
        if let Some(n) = parsed {
            indexed.push((n, v))
        } else {
            other.push(v)
        }
    }
    indexed.sort_by_key(|v| v.0);
    indexed.into_iter().map(|x| x.1).chain(other).collect()
}
fn pos(v: &Value) -> Result<Point, TargetError> {
    Ok(Point {
        x: v["x"].as_f64().ok_or(TargetError::Invalid)?,
        y: v["y"].as_f64().ok_or(TargetError::Invalid)?,
    })
}
fn same(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    if let (Some(a), Some(b)) = (a.as_f64(), b.as_str().and_then(|s| s.parse::<f64>().ok())) {
        return a == b;
    }
    if let (Some(a), Some(b)) = (a.as_str().and_then(|s| s.parse::<f64>().ok()), b.as_f64()) {
        return a == b;
    }
    false
}
fn ignored(skip: &Value, id: &Value) -> bool {
    let key = if let Some(s) = id.as_str() {
        s.to_string()
    } else {
        id.to_string()
    };
    skip.get(key).is_some_and(truthy)
}
pub fn lookup(entities: &Value, filter: &Value) -> Result<Vec<Value>, TargetError> {
    let entities = entities.as_object().ok_or(TargetError::Invalid)?;
    let filter = filter.as_object().ok_or(TargetError::Invalid)?;
    Ok(ordered(entities)
        .into_iter()
        .filter(|e| {
            filter
                .iter()
                .all(|(k, v)| same(e.get(k).unwrap_or(&Value::Null), v))
        })
        .cloned()
        .collect())
}
pub fn by_position(entities: &Value, options: &Value) -> Result<Vec<Value>, TargetError> {
    let entities = entities.as_object().ok_or(TargetError::Invalid)?;
    let team = &options["teamId"];
    let origin = pos(&options["pos"])?;
    let range = options["range"].as_f64().ok_or(TargetError::Invalid)?;
    let line = truthy(&options["isLine"]);
    let skip = options["skipAttr"].as_str().unwrap_or("");
    let count = options["targetCount"].as_u64().unwrap_or(0) as usize;
    let mut result = Vec::new();
    for e in ordered(entities) {
        if !same(&e["teamId"], team) || !skip.is_empty() && e.get(skip).is_some_and(truthy) {
            continue;
        }
        let target = pos(e)?;
        let hit = if line {
            match options["direction"].as_str() {
                Some("left") => combat_formula::in_range_x_half(origin, target, range, true),
                Some("right") => combat_formula::in_range_x_half(origin, target, range, false),
                _ => false,
            }
        } else {
            combat_formula::in_range(origin, target, range)
        };
        if hit {
            result.push(e.clone())
        }
        if result.len() == count {
            break;
        }
    }
    Ok(result)
}
pub fn by_xrange(
    entities: &Value,
    origin: &Value,
    team: &Value,
    range: f64,
) -> Result<Vec<Value>, TargetError> {
    let mut out = Vec::new();
    let origin = pos(origin)?;
    for e in ordered(entities.as_object().ok_or(TargetError::Invalid)?) {
        if same(&e["teamId"], team) && combat_formula::in_range_x(origin, pos(e)?, range) {
            out.push(e.clone())
        }
    }
    Ok(out)
}
pub fn estimate(
    entities: &Value,
    team: &Value,
    mode: &str,
    field: &str,
    skip: &Value,
    allow_invincible: bool,
) -> Result<Option<Value>, TargetError> {
    let mut selected: Option<Value> = None;
    let mut score = 0.0;
    for e in ordered(entities.as_object().ok_or(TargetError::Invalid)?) {
        if !same(&e["teamId"], team)
            || ignored(skip, &e["entityId"])
            || !allow_invincible && truthy(&e["invincible"])
            || truthy(&e["isShip"])
            || truthy(&e["isSummon"])
        {
            continue;
        }
        let v = e[field].as_f64().ok_or(TargetError::Invalid)?;
        if selected.is_none() || (mode == "min" && v < score) || (mode == "max" && v > score) {
            selected = Some(e.clone());
            score = v;
        }
    }
    Ok(selected)
}
pub fn distance_estimate(
    entities: &Value,
    team: &Value,
    origin: &Value,
    skip: &Value,
    mode: &str,
) -> Result<Option<Value>, TargetError> {
    let origin = pos(origin)?;
    let mut selected = None;
    let mut score = 0.0;
    for e in ordered(entities.as_object().ok_or(TargetError::Invalid)?) {
        if !same(&e["teamId"], team)
            || ignored(skip, &e["entityId"])
            || truthy(&e["invincible"])
            || truthy(&e["isShip"])
        {
            continue;
        }
        let d = combat_formula::distance(origin, pos(e)?);
        if score == 0.0 {
            score = d
        }
        if selected.is_none() {
            selected = Some(e.clone());
        }
        if (mode == "min" && d < score) || (mode == "max" && d > score) {
            score = d;
            selected = Some(e.clone());
        }
    }
    Ok(selected)
}
pub fn random_target(
    entities: &Value,
    team: &Value,
    index: usize,
) -> Result<Option<Value>, TargetError> {
    let matches = ordered(entities.as_object().ok_or(TargetError::Invalid)?)
        .into_iter()
        .filter(|e| same(&e["teamId"], team))
        .collect::<Vec<_>>();
    Ok(matches.get(index).map(|v| (*v).clone()))
}
