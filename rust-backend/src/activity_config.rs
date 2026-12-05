//! Applying persisted web configuration to the base daily activity panel.
//! Other event types and custom events still need their own adapters.
use serde_json::{json, Value};

#[derive(Debug)]
pub enum ConfigError {
    Invalid,
    Overflow,
}

pub(crate) fn description(items: &Value) -> Result<String, ConfigError> {
    let rows = items.as_array().ok_or(ConfigError::Invalid)?;
    let mut parts = Vec::new();
    for row in rows {
        let id = row["entityId"].as_i64().ok_or(ConfigError::Invalid)?;
        let count = row["count"].as_i64().ok_or(ConfigError::Invalid)?;
        let extra = &row["extra"];
        let suffix = if let Some(star) = extra["star"].as_i64().filter(|v| *v != 0) {
            format!("_star_{star}")
        } else if id == 351 {
            extra["id"]
                .as_i64()
                .filter(|v| *v != 0)
                .map_or_else(String::new, |v| format!("_id_{v}"))
        } else {
            String::new()
        };
        parts.push(format!("{id}{suffix}x{count}"));
    }
    Ok(parts.join(","))
}

pub fn apply_task_active(
    player: &mut Value,
    config: &Value,
    now_ms: i64,
) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "task_active")
}

pub fn apply_login(player: &mut Value, config: &Value, now_ms: i64) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "privateLogin")
}

pub fn apply_vip(player: &mut Value, config: &Value, now_ms: i64) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "upgradeVip")
}

pub fn apply_dream_quest(
    player: &mut Value,
    config: &Value,
    now_ms: i64,
) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "dreamRollQuest")
}

pub fn apply_card(player: &mut Value, config: &Value, now_ms: i64) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "buyCard7day")
}

pub fn is_open(config: &Value, now_ms: i64) -> Result<bool, ConfigError> {
    if config.get("enabled").is_some_and(|v| v != true) {
        return Ok(false);
    }
    let Some(start) = config.get("start") else {
        return Ok(true);
    };
    let start = start.as_i64().ok_or(ConfigError::Invalid)?;
    let end = config["end"].as_i64().ok_or(ConfigError::Invalid)?;
    let until = config
        .get("until")
        .map_or(Some(0), Value::as_i64)
        .ok_or(ConfigError::Invalid)?;
    let step = match config["repeat"].as_str().unwrap_or("none") {
        "daily" => 86_400,
        "weekly" => 604_800,
        "none" => 0,
        _ => return Err(ConfigError::Invalid),
    };
    let offset = if step == 0 {
        0
    } else {
        now_ms
            .div_euclid(1000)
            .checked_sub(start)
            .ok_or(ConfigError::Overflow)?
            .div_euclid(step)
            .max(0)
            .checked_mul(step)
            .ok_or(ConfigError::Overflow)?
    };
    let begin = start
        .checked_add(offset)
        .and_then(|v| v.checked_mul(1000))
        .ok_or(ConfigError::Overflow)?;
    let finish = end
        .checked_add(offset)
        .and_then(|v| v.checked_mul(1000))
        .ok_or(ConfigError::Overflow)?;
    let until = until.checked_mul(1000).ok_or(ConfigError::Overflow)?;
    Ok(config["deleted"] != true
        && begin <= now_ms
        && now_ms < finish
        && (until == 0 || now_ms < until))
}

pub fn apply_save(
    player: &mut Value,
    config: &Value,
    now_ms: i64,
    name: &str,
) -> Result<(), ConfigError> {
    if !matches!(
        name,
        "saveGemUpgradeLevel" | "saveGemUpgradeLevelFree" | "privateSelect"
    ) {
        return Err(ConfigError::Invalid);
    }
    apply_panel(player, config, now_ms, name)
}

pub fn apply_repeat(player: &mut Value, config: &Value, now_ms: i64) -> Result<(), ConfigError> {
    apply_panel(player, config, now_ms, "endless_reward")
}

fn apply_panel(
    player: &mut Value,
    config: &Value,
    now_ms: i64,
    name: &str,
) -> Result<(), ConfigError> {
    let mut copy = player.clone();
    let selected = copy["privateActivities"]["selected"].as_u64().unwrap_or(0) as usize;
    let period = copy["activity"]["map"][name]["privateClaimPeriod"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let claimed = copy["privateActivities"]["claims"][name][&period]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let target = copy["activity"]["map"][name]
        .as_object_mut()
        .ok_or(ConfigError::Invalid)?;
    if let Some(text) = config["description"].as_str().filter(|v| !v.is_empty()) {
        target.insert("desc".into(), json!(text));
    }
    let enabled = config.get("enabled").map_or(true, |v| v == true);
    let mut open = enabled;
    if let Some(start) = config.get("start") {
        let start = start.as_i64().ok_or(ConfigError::Invalid)?;
        let end = config["end"].as_i64().ok_or(ConfigError::Invalid)?;
        let until = config
            .get("until")
            .map_or(Some(0), Value::as_i64)
            .ok_or(ConfigError::Invalid)?;
        let step = match config["repeat"].as_str().unwrap_or("none") {
            "daily" => 86_400,
            "weekly" => 604_800,
            "none" => 0,
            _ => return Err(ConfigError::Invalid),
        };
        let offset = if step == 0 {
            0
        } else {
            now_ms
                .div_euclid(1000)
                .checked_sub(start)
                .ok_or(ConfigError::Overflow)?
                .div_euclid(step)
                .max(0)
                .checked_mul(step)
                .ok_or(ConfigError::Overflow)?
        };
        let begin = start.checked_add(offset).ok_or(ConfigError::Overflow)?;
        let finish = end.checked_add(offset).ok_or(ConfigError::Overflow)?;
        let begin_ms = begin.checked_mul(1000).ok_or(ConfigError::Overflow)?;
        let finish_ms = finish.checked_mul(1000).ok_or(ConfigError::Overflow)?;
        let until_ms = until.checked_mul(1000).ok_or(ConfigError::Overflow)?;
        target.insert("start_time".into(), json!(begin_ms));
        target.insert(
            "end_time".into(),
            json!(if until != 0 {
                finish_ms.min(until_ms)
            } else {
                finish_ms
            }),
        );
        open = enabled
            && config["deleted"] != true
            && begin_ms <= now_ms
            && now_ms < finish_ms
            && (until == 0 || now_ms < until_ms);
    }
    if !open {
        target.insert("start_time".into(), json!(0));
        target.insert("end_time".into(), json!(1));
    }
    let reach = target
        .get("reachMap")
        .and_then(Value::as_object)
        .cloned()
        .ok_or(ConfigError::Invalid)?;
    let rewards = target
        .get_mut("rewards")
        .and_then(Value::as_array_mut)
        .ok_or(ConfigError::Invalid)?;
    if let Some(overrides) = config.get("rewards") {
        for (i, items) in overrides
            .as_array()
            .ok_or(ConfigError::Invalid)?
            .iter()
            .enumerate()
        {
            if let Some(row) = rewards.get_mut(i) {
                row["dropListDesc"] = json!(description(items)?);
            }
        }
    }
    if let Some(needs) = config.get("tierNeeds").filter(|_| {
        name == "task_active"
            || name == "privateLogin"
            || name == "upgradeVip"
            || name == "dreamRollQuest"
            || name == "saveGemUpgradeLevel"
            || name == "saveGemUpgradeLevelFree"
    }) {
        for (i, need) in needs
            .as_array()
            .ok_or(ConfigError::Invalid)?
            .iter()
            .enumerate()
        {
            let row = rewards.get_mut(i).ok_or(ConfigError::Invalid)?;
            let need_map = need.as_object().ok_or(ConfigError::Invalid)?;
            let mut ready = true;
            for (key, threshold) in need_map {
                let threshold = threshold.as_i64().ok_or(ConfigError::Invalid)?;
                let current = reach
                    .get(key)
                    .map_or(Some(0), Value::as_i64)
                    .ok_or(ConfigError::Invalid)?;
                ready &= current >= threshold;
            }
            row["needMap"] = need.clone();
            if row["status"] != 3 {
                row["status"] = json!(if ready { 2 } else { 1 });
            }
        }
    }
    if matches!(
        name,
        "upgradeVip" | "dreamRollQuest" | "saveGemUpgradeLevel" | "saveGemUpgradeLevelFree"
    ) {
        if let Some(tiers) = config.get("extraTiers") {
            for tier in tiers.as_array().ok_or(ConfigError::Invalid)? {
                let need = tier["needMap"].as_object().ok_or(ConfigError::Invalid)?;
                let mut ready = true;
                for (key, threshold) in need {
                    let required = threshold.as_i64().ok_or(ConfigError::Invalid)?;
                    let current = reach
                        .get(key)
                        .map_or(Some(0), Value::as_i64)
                        .ok_or(ConfigError::Invalid)?;
                    ready &= current >= required;
                }
                let status = if claimed.contains(&json!(rewards.len())) {
                    3
                } else if ready {
                    2
                } else {
                    1
                };
                rewards.push(json!({"dropListDesc":description(&tier["items"])?,"needMap":need,"status":status,"desc":""}));
            }
        }
    }
    if name == "privateSelect" {
        if let Some(options) = config
            .get("options")
            .and_then(Value::as_object)
            .filter(|v| !v.is_empty())
        {
            let choices = options
                .get("choices")
                .and_then(Value::as_array)
                .ok_or(ConfigError::Invalid)?;
            let values: Vec<String> = choices.iter().map(description).collect::<Result<_, _>>()?;
            let choice = values.get(selected).ok_or(ConfigError::Invalid)?.clone();
            rewards.get_mut(0).ok_or(ConfigError::Invalid)?["dropListDesc"] = json!(choice);
            target.insert("selectDropListDescs".into(), json!(values));
        }
    }
    *player = copy;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_configuration_does_not_partially_change_panel() {
        let mut p = json!({"activity":{"map":{"task_active":{"desc":"old","reachMap":{},"rewards":[{"status":1}]}}}});
        let before = p.clone();
        let cfg = json!({"description":"new","rewards":[[{"entityId":101}]]});
        assert!(apply_task_active(&mut p, &cfg, 1_800_000_000_000).is_err());
        assert_eq!(p, before);
    }
}
