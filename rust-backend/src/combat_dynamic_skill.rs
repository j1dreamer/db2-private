//! Commands for periodic skills. The caller resolves entities and executes skills.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum SkillError {
    Invalid,
    Unsupported,
}
/// `resolved` is the target selected by the battle area (or null when absent).
/// `skill_template` is the created child skill before callback-specific changes.
/// The caller must execute the returned command and then call `finish` with its result.
pub fn prepare(
    attacker: &mut Value,
    resolved: &Value,
    data: &Value,
    skill_template: &Value,
) -> Result<Vec<Value>, SkillError> {
    let kind = data["skillData"]["kindId"]
        .as_i64()
        .ok_or(SkillError::Invalid)?
        .to_string();
    let typ = data["dynamicType"].as_i64().ok_or(SkillError::Invalid)?;
    if typ != 1 && typ != 2 {
        return Err(SkillError::Unsupported);
    }
    if resolved.is_null() {
        return Ok(Vec::new());
    }
    if resolved["entityId"].is_null() {
        return Err(SkillError::Invalid);
    }
    let mut a = attacker.clone();
    let parent = a["fightSkills"][&kind]
        .as_object_mut()
        .ok_or(SkillError::Invalid)?;
    let mut skill = skill_template.clone();
    if !skill.is_object() {
        return Err(SkillError::Invalid);
    }
    if typ == 1 {
        if data["skillData"]["isSameTeam"] != skill["data"]["isSameTeam"] {
            parent.shift_remove("position");
            parent.shift_remove("targets");
        }
        if data["skillData"]["targetType"] == json!(1) {
            parent.shift_remove("targets");
        }
        skill["position"] = parent.get("position").cloned().unwrap_or(Value::Null);
        skill["targets"] = parent.get("targets").cloned().unwrap_or(Value::Null);
    }
    skill["isCallback"] = json!(true);
    if typ == 2 && crate::combat_truth::truth(&data["extra"]["targetOnce"]) {
        let mut ids = Vec::new();
        for id in parent
            .get("usedTargetIds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .chain(std::iter::once(resolved["entityId"].clone()))
        {
            if !ids.contains(&id) {
                ids.push(id)
            }
        }
        parent.insert("usedTargetIds".into(), json!(ids));
        skill["usedTargetIds"] = json!(ids);
    }
    let events = vec![json!(["useSkill", skill, resolved["entityId"]])];
    *attacker = a;
    Ok(events)
}
/// Record passive buff IDs after the child skill has actually run.
pub fn finish(
    attacker: &mut Value,
    data: &Value,
    skill: &Value,
    use_result: &Value,
) -> Result<(), SkillError> {
    if data["dynamicType"] != json!(2) || skill["data"]["type"] != json!(3) {
        return Ok(());
    }
    let Some(groups) = use_result["buffInfos"].as_object() else {
        return Ok(());
    };
    let mut ids = Vec::new();
    for buffs in groups.values() {
        for buff in buffs.as_array().ok_or(SkillError::Invalid)? {
            ids.push(buff["buffId"].clone());
        }
    }
    attacker["passiveBuffIds"]
        .as_array_mut()
        .ok_or(SkillError::Invalid)?
        .extend(ids);
    Ok(())
}
