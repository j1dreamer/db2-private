//! Restricted activity reward claims: only the daily activity-point panel.
use crate::{activity_config, activity_daily, drops, rewards::Rewards, storage::WriteError};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

fn config(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(raw) => Ok(serde_json::from_str(&raw)?),
        None => Ok(json!({})),
    }
}

/// Build the base panel and apply its persisted settings within the same snapshot.
pub fn refresh(tx: &Transaction<'_>, player: &mut Value, now: i64) -> Result<(), WriteError> {
    let dream = config(tx, "dream")?;
    let cycle = if let Some(start) = dream.get("start") {
        let start = start.as_i64().ok_or(WriteError::Rejected)?;
        let step = match dream["repeat"].as_str().unwrap_or("none") {
            "daily" => 86_400,
            "weekly" => 604_800,
            "none" => 0,
            _ => return Err(WriteError::Rejected),
        };
        let offset = if step == 0 {
            0
        } else {
            now.div_euclid(1000)
                .checked_sub(start)
                .ok_or(WriteError::Rejected)?
                .div_euclid(step)
                .max(0)
                .checked_mul(step)
                .ok_or(WriteError::Rejected)?
        };
        Some(start.checked_add(offset).ok_or(WriteError::Rejected)?)
    } else {
        None
    };
    activity_daily::refresh(player, now, cycle).map_err(|_| WriteError::Rejected)?;
    activity_config::apply_task_active(player, &config(tx, "task_active")?, now)
        .map_err(|_| WriteError::Rejected)
}

pub fn claim(
    tx: &Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let names = args
        .get("activityNames")
        .and_then(Value::as_array)
        .ok_or(WriteError::Rejected)?;
    let indices = args
        .get("rewardIdxs")
        .and_then(Value::as_array)
        .ok_or(WriteError::Rejected)?;
    if names.is_empty() || names.len() > 50 || names.len() != indices.len() {
        return Err(WriteError::Rejected);
    }
    let mut selected = Vec::new();
    let mut unique = HashSet::new();
    for (name, index) in names.iter().zip(indices) {
        if name.as_str() != Some("task_active") {
            return Err(WriteError::Rejected);
        }
        let index = match index {
            Value::Number(n) => n.as_u64(),
            Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                s.parse().ok()
            }
            _ => None,
        }
        .filter(|v| *v <= 1000)
        .ok_or(WriteError::Rejected)?;
        if !unique.insert(index) {
            return Err(WriteError::Rejected);
        }
        selected.push(index);
    }
    let panel = &player["activity"]["map"]["task_active"];
    let start = panel["start_time"].as_i64().ok_or(WriteError::Rejected)?;
    let end = panel["end_time"].as_i64().ok_or(WriteError::Rejected)?;
    if now < start || now >= end {
        return Err(WriteError::Rejected);
    }
    let period = panel["privateClaimPeriod"]
        .as_str()
        .ok_or(WriteError::Rejected)?
        .to_owned();
    let rows = panel["rewards"].as_array().ok_or(WriteError::Rejected)?;
    let mut entries = Vec::new();
    for index in &selected {
        let row = rows.get(*index as usize).ok_or(WriteError::Rejected)?;
        if row["status"] != 2 {
            return Err(WriteError::Rejected);
        }
        entries.extend(drops::description(&row["dropListDesc"]).map_err(|_| WriteError::Rejected)?);
    }
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    for index in &selected {
        tx.execute(
            "INSERT INTO activity_claims(player,name,period,idx) VALUES(?1,'task_active',?2,?3)",
            params![id, period, *index as i64],
        )?;
    }
    let claims = player["privateActivities"]["claims"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let activity = claims
        .entry("task_active")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let period_claims = activity
        .entry(period.clone())
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or(WriteError::Rejected)?;
    period_claims.extend(selected.iter().map(|index| json!(index)));
    let counts = rewards
        .grant(player, &entries, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh(tx, player, now)?;
    let events: Vec<Value> = selected
        .iter()
        .map(|index| json!(["task_active", index]))
        .collect();
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'claim_events',?2)",
        params![
            now / 1000,
            json!({"player":id,"events":events,"rewards":counts}).to_string()
        ],
    )?;
    Ok(counts)
}
