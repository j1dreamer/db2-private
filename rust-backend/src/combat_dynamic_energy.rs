//! Commands emitted by periodic energy effects. The battle engine executes them.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum EnergyError {
    Invalid,
    Unsupported,
}
/// `team` must contain living same-team entities in the area's native order.
pub fn tick(target: &Value, team: &[Value], data: &Value) -> Result<Vec<Value>, EnergyError> {
    let amount = data["extra"]["mp"].as_f64().ok_or(EnergyError::Invalid)?
        + data["extra"]["growth"].as_f64().unwrap_or(0.0)
            * data["skillLevel"].as_f64().ok_or(EnergyError::Invalid)?;
    if !amount.is_finite() {
        return Err(EnergyError::Invalid);
    }
    let mut commands = Vec::new();
    match data["dynamicType"].as_i64() {
        Some(4) => {
            if amount > 0.0 {
                commands.push(json!(["recoverMp", target["entityId"], amount, true]));
            } else if !crate::combat_truth::truth(&target["unReduceMp"]) {
                commands.push(json!(["reduceMp", target["entityId"], -amount, true]));
            }
        }
        Some(5) => {
            for c in team {
                if c["teamId"] != target["teamId"] || c["died"] != false {
                    return Err(EnergyError::Invalid);
                }
                commands.push(json!(["recoverMp", c["entityId"], amount, true]));
            }
        }
        _ => return Err(EnergyError::Unsupported),
    }
    Ok(commands)
}
