//! Planning of buff activation in original iteration order. The engine executes
//! the returned use commands and dispatches the final activatePassive event.
use serde_json::{json, Map, Value};
#[derive(Debug)]
pub enum ActivateError {
    Invalid,
}
/// Buff definitions have already been resolved from the game tables. A roll is
/// consumed only when the buff's hit rate is positive. IDs include missed buffs.
pub fn plan(
    target: &Value,
    attacker: &Value,
    definitions: &[Value],
    skill: &Value,
    level: &Value,
    next_id: u64,
    rolls: &[f64],
) -> Result<Value, ActivateError> {
    if target["entityId"].is_null() || attacker["entityId"].is_null() {
        return Err(ActivateError::Invalid);
    }
    let mut recipient = target["entityId"].clone();
    let mut infos = Map::new();
    let mut commands = Vec::new();
    let mut used = 0usize;
    let mut id = next_id;
    for entry in definitions {
        let mut data = entry.clone();
        let obj = data.as_object_mut().ok_or(ActivateError::Invalid)?;
        obj.insert("skillData".into(), skill.clone());
        obj.insert("skillLevel".into(), level.clone());
        let hit = data["hitRate"]
            .as_f64()
            .filter(|v| *v != 0.0)
            .or_else(|| data["extra"]["hitRate"].as_f64())
            .unwrap_or(0.0);
        if !hit.is_finite() {
            return Err(ActivateError::Invalid);
        }
        let hit_success = if hit > 0.0 {
            let roll = *rolls
                .get(used)
                .filter(|v| v.is_finite() && **v >= 0.0 && **v < 1.0)
                .ok_or(ActivateError::Invalid)?;
            used += 1;
            roll < hit
        } else {
            true
        };
        if hit_success {
            if data["isAttacker"] == true {
                recipient = attacker["entityId"].clone()
            }
            let key = match &recipient {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(ActivateError::Invalid),
            };
            let mut item = Map::new();
            for k in ["kindId", "effectId", "wordId"] {
                if let Some(v) = data.get(k) {
                    item.insert(k.into(), v.clone());
                }
            }
            infos
                .entry(key)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or(ActivateError::Invalid)?
                .push(json!({"buffId":id,"hited":true,"interrupt":false,"data":item}));
            commands.push(json!(["use", id, recipient, attacker["entityId"], data]));
        }
        id = id.checked_add(1).ok_or(ActivateError::Invalid)?;
    }
    Ok(
        json!({"commands":commands,"recipient":recipient,"buffInfos":infos,"nextId":id,"rollsUsed":used}),
    )
}
