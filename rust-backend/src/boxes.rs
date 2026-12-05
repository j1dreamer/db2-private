//! Atomic operations for ordinary and selectable inventory boxes.
use crate::{
    drops::{self, DropError},
    rewards::{RewardError, Rewards},
};
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
#[derive(Debug)]
pub enum BoxError {
    InvalidItem,
    InvalidAmount,
    InvalidChoice,
    ClientOutdated,
    NotBox,
    NeedsChoice,
    NotSelectable,
    MissingRewards,
    Drop(DropError),
    Reward(RewardError),
    Overflow,
}
impl From<DropError> for BoxError {
    fn from(e: DropError) -> Self {
        Self::Drop(e)
    }
}
impl From<RewardError> for BoxError {
    fn from(e: RewardError) -> Self {
        Self::Reward(e)
    }
}
pub enum Choice {
    Indices(Vec<usize>),
    Counts(Vec<(usize, i64)>),
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn prepare(
    rewards: &Rewards,
    p: &Value,
    index: i64,
    count: i64,
    now: i64,
) -> Result<(Value, Value), BoxError> {
    if index < 0 {
        return Err(BoxError::InvalidItem);
    }
    let item = p
        .pointer("/bag/items")
        .and_then(|v| v.get(index.to_string()))
        .ok_or(BoxError::InvalidItem)?;
    let expire = item.get("expireTime").and_then(Value::as_i64).unwrap_or(0);
    if expire != 0 && expire < now {
        return Err(BoxError::InvalidItem);
    }
    let have = item["count"].as_i64().ok_or(BoxError::InvalidItem)?;
    if count < 1 || count > 1000 || count > have {
        return Err(BoxError::InvalidAmount);
    }
    let id = item["kindId"].as_i64().ok_or(BoxError::InvalidItem)?;
    let row = rewards
        .entities
        .get(id)
        .map_err(|_| BoxError::InvalidItem)?;
    if row["type"] != "box" {
        return Err(BoxError::NotBox);
    }
    let mut cfg = row
        .get("extra")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for field in ["dropListDesc", "rdDropListDesc", "selectCount"] {
        if let Some(v) = item.get(field) {
            cfg.insert(field.into(), v.clone());
        }
    }
    Ok((item.clone(), Value::Object(cfg)))
}
fn take(p: &mut Value, index: i64, count: i64) -> Result<i64, BoxError> {
    let items = p
        .pointer_mut("/bag/items")
        .and_then(Value::as_object_mut)
        .ok_or(BoxError::InvalidItem)?;
    let key = index.to_string();
    let item = items.get_mut(&key).ok_or(BoxError::InvalidItem)?;
    let remaining = item["count"]
        .as_i64()
        .ok_or(BoxError::InvalidItem)?
        .checked_sub(count)
        .ok_or(BoxError::InvalidAmount)?;
    if remaining < 0 {
        return Err(BoxError::InvalidAmount);
    }
    if remaining == 0 {
        items.shift_remove(&key);
    } else {
        item["count"] = json!(remaining)
    }
    Ok(remaining)
}
/// Open fixed/random boxes; the callback is injectable for deterministic testing.
pub fn open_with(
    rewards: &Rewards,
    player: &mut Value,
    index: i64,
    count: i64,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, BoxError> {
    let (item, cfg) = prepare(rewards, player, index, count, now)?;
    if truthy(&cfg["selectCount"]) {
        return Err(BoxError::NeedsChoice);
    }
    if !truthy(&cfg["dropListDesc"]) && !truthy(&cfg["rdDropListDesc"]) {
        return Err(BoxError::MissingRewards);
    }
    let mut list = Vec::new();
    for _ in 0..count {
        list.extend(drops::description(&cfg["dropListDesc"])?);
        if truthy(&cfg["rdDropListDesc"]) {
            list.extend(drops::random_description_with(
                cfg["rdDropListDesc"]
                    .as_str()
                    .ok_or(BoxError::MissingRewards)?,
                below,
            )?);
        }
    }
    let mut copy = player.clone();
    take(
        &mut copy,
        item["idx"].as_i64().ok_or(BoxError::InvalidItem)?,
        count,
    )?;
    let result = rewards.grant_box(&mut copy, &list, now)?;
    *player = copy;
    Ok(result)
}
pub fn open(
    rewards: &Rewards,
    player: &mut Value,
    index: i64,
    count: i64,
    now: i64,
) -> Result<Value, BoxError> {
    let mut rng = rand::rngs::OsRng;
    open_with(rewards, player, index, count, now, &mut |n| {
        rng.gen_range(0..n)
    })
}
/// Select rewards by indices (one selection repeated for each box) or per-choice counts.
pub fn select(
    rewards: &Rewards,
    player: &mut Value,
    index: i64,
    count: i64,
    choice: Choice,
    revision: Option<i64>,
    now: i64,
) -> Result<Value, BoxError> {
    let (item, cfg) = prepare(rewards, player, index, count, now)?;
    if item["kindId"] == 724 && revision != Some(16) {
        return Err(BoxError::ClientOutdated);
    }
    let required = cfg["selectCount"].as_u64().unwrap_or(0) as usize;
    let choices = drops::description(&cfg["dropListDesc"])?;
    if required == 0 || choices.is_empty() {
        return Err(BoxError::NotSelectable);
    }
    let mut selected = Vec::new();
    let mut seen = HashSet::new();
    match choice {
        Choice::Indices(indices) => {
            if indices.len() != required {
                return Err(BoxError::InvalidChoice);
            }
            for i in indices {
                if i >= choices.len() || !seen.insert(i) {
                    return Err(BoxError::InvalidChoice);
                }
                selected.push((i, count));
            }
        }
        Choice::Counts(counts) => {
            if required != 1 || counts.len() > choices.len() {
                return Err(BoxError::InvalidChoice);
            }
            let mut sum = 0i64;
            for (i, n) in counts {
                if i >= choices.len() || n < 0 || n > count || !seen.insert(i) {
                    return Err(BoxError::InvalidChoice);
                }
                sum = sum.checked_add(n).ok_or(BoxError::Overflow)?;
                selected.push((i, n));
            }
            if sum != count {
                return Err(BoxError::InvalidChoice);
            }
        }
    }
    let mut list = Vec::new();
    for (i, n) in selected {
        if n == 0 {
            continue;
        }
        let mut reward = choices[i].clone();
        let amount = reward["count"]
            .as_i64()
            .ok_or(BoxError::InvalidChoice)?
            .checked_mul(n)
            .ok_or(BoxError::Overflow)?;
        reward["count"] = json!(amount);
        list.push(reward);
    }
    let mut copy = player.clone();
    let remaining = take(
        &mut copy,
        item["idx"].as_i64().ok_or(BoxError::InvalidItem)?,
        count,
    )?;
    let awarded = rewards.grant_box(&mut copy, &list, now)?;
    let mut response = Map::new();
    response.insert("boxOpenedCount".into(), json!(count));
    response.insert("boxRemainingCount".into(), json!(remaining));
    if awarded.as_object().is_some_and(|o| !o.is_empty()) {
        response.insert("entityCountMap".into(), awarded);
    }
    *player = copy;
    Ok(Value::Object(response))
}

/// Opens up to 1,000 eligible box instances, excluding selections and expired items.
pub fn open_all_with(
    rewards: &Rewards,
    player: &mut Value,
    now: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, BoxError> {
    let keys: Vec<String> = player
        .pointer("/bag/items")
        .and_then(Value::as_object)
        .ok_or(BoxError::InvalidItem)?
        .keys()
        .cloned()
        .collect();
    let mut p = player.clone();
    let mut totals = Map::new();
    let mut total = 0i64;
    for key in keys {
        let Some(item) = p.pointer("/bag/items").and_then(|v| v.get(&key)).cloned() else {
            continue;
        };
        let id = item["kindId"].as_i64().ok_or(BoxError::InvalidItem)?;
        let row = rewards
            .entities
            .get(id)
            .map_err(|_| BoxError::InvalidItem)?;
        let mut cfg = row["extra"].as_object().cloned().unwrap_or_default();
        for field in ["dropListDesc", "rdDropListDesc", "selectCount"] {
            if let Some(v) = item.get(field) {
                cfg.insert(field.into(), v.clone());
            }
        }
        let expire = item["expireTime"].as_i64().unwrap_or(0);
        if (expire == 0 || expire >= now)
            && row["type"] == "box"
            && !cfg.get("selectCount").is_some_and(truthy)
            && (cfg.get("dropListDesc").is_some_and(truthy)
                || cfg.get("rdDropListDesc").is_some_and(truthy))
        {
            let count = item["count"]
                .as_i64()
                .ok_or(BoxError::InvalidItem)?
                .min(1000 - total);
            if count == 0 {
                break;
            }
            let index = item["idx"].as_i64().ok_or(BoxError::InvalidItem)?;
            let out = open_with(rewards, &mut p, index, count, now, below)?;
            for (k, v) in out.as_object().ok_or(BoxError::InvalidItem)? {
                let amount = v.as_i64().ok_or(BoxError::InvalidItem)?;
                let old = totals.get(k).and_then(Value::as_i64).unwrap_or(0);
                totals.insert(
                    k.clone(),
                    json!(old.checked_add(amount).ok_or(BoxError::Overflow)?),
                );
            }
            total += count;
        }
    }
    if total == 0 {
        return Err(BoxError::MissingRewards);
    }
    *player = p;
    Ok(Value::Object(totals))
}
pub fn open_all(rewards: &Rewards, player: &mut Value, now: i64) -> Result<Value, BoxError> {
    let mut rng = rand::rngs::OsRng;
    open_all_with(rewards, player, now, &mut |n| rng.gen_range(0..n))
}
/// Grants a single eligible honour-level reward atomically.
pub fn honour(
    rewards: &Rewards,
    player: &mut Value,
    level: i64,
    now: i64,
) -> Result<Value, BoxError> {
    if !(1..=16).contains(&level) {
        return Err(BoxError::InvalidAmount);
    }
    let cfg = rewards
        .entities
        .constants()
        .pointer("/server/HONOUR/CONSTS")
        .ok_or(BoxError::InvalidItem)?;
    let required = cfg["POINT_BETWEEN"]
        .get(level as usize)
        .and_then(Value::as_i64)
        .ok_or(BoxError::InvalidItem)?;
    if player["honourPoint"].as_i64().unwrap_or(0) < required
        || player["honourReceivedMap"]
            .get(level.to_string())
            .is_some_and(truthy)
    {
        return Err(BoxError::InvalidChoice);
    }
    let entries = drops::description(
        cfg["LEVEL_REWARD_MAP"]
            .get(level.to_string())
            .ok_or(BoxError::InvalidItem)?,
    )
    .map_err(BoxError::Drop)?;
    let mut p = player.clone();
    if p.get("honourReceivedMap").is_none() {
        p["honourReceivedMap"] = json!({})
    }
    p["honourReceivedMap"][level.to_string()] = json!(true);
    let result = rewards.grant(&mut p, &entries, now)?;
    *player = p;
    Ok(result)
}
