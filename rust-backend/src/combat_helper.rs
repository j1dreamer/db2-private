//! Helper special effects. Target selection and nested activation are executed
//! by the battle engine in the order represented by returned commands.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum HelperError {
    Invalid,
    Unsupported,
}
/// `resolved_team` is supplied by the engine after area and optional skill
/// targeting. It must preserve the original area/skill iteration order.
pub fn plan(
    character: &Value,
    data: &Value,
    resolved_team: &[Value],
) -> Result<Vec<Value>, HelperError> {
    let mut out = Vec::new();
    let extra = &data["extra"];
    match data["effect"].as_str() {
        Some("helperMaster") => {
            let master = &character["master"];
            if !master.is_object() {
                return Err(HelperError::Invalid);
            }
            if crate::combat_truth::truth(&master["died"]) {
                return Ok(out);
            }
            if crate::combat_truth::truth(&extra["maxHpRate"]) {
                let rate = extra["maxHpRate"].as_f64().ok_or(HelperError::Invalid)?;
                let max = master["maxHp"].as_f64().ok_or(HelperError::Invalid)?;
                out.push(json!([
                    "recoverHp",
                    master["entityId"],
                    (max * rate).abs(),
                    true,
                    true
                ]));
            }
            if crate::combat_truth::truth(&extra["mp"]) {
                out.push(json!(["recoverMp", master["entityId"], extra["mp"], true]));
            }
        }
        Some("helperTeam") => {
            for c in resolved_team {
                if c["entityId"].is_null() {
                    return Err(HelperError::Invalid);
                }
                out.push(json!([
                    "activate",
                    c["entityId"],
                    extra["buffIds"],
                    data["skillData"],
                    data["skillLevel"]
                ]));
            }
        }
        _ => return Err(HelperError::Unsupported),
    }
    Ok(out)
}
/// Team requested from the area. The engine may then apply optional skill targeting.
pub fn target_request(character: &Value, data: &Value) -> Result<Value, HelperError> {
    if data["effect"] != "helperTeam" {
        return Err(HelperError::Unsupported);
    }
    let team = if crate::combat_truth::truth(&data["extra"]["isSameTeam"]) {
        &character["teamId"]
    } else {
        &character["targetTeamId"]
    };
    if team.is_null() {
        return Err(HelperError::Invalid);
    }
    Ok(json!({"teamId":team,"skillId":data["extra"]["getTargetsSkillId"]}))
}
