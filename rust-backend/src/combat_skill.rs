//! Combat skill preconditions and cast/shake timing. Skill effects are not yet
//! implemented here; callers must execute the emitted commands in battle state.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum SkillError {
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
fn num(v: &Value, k: &str) -> Result<f64, SkillError> {
    v[k].as_f64().ok_or(SkillError::Invalid)
}
fn status(s: &str) -> Value {
    json!({"status":s})
}
/// Validate the requested skill. `context` contains trusted area state and the
/// server's configured manual/revive skill IDs, not client-submitted verdicts.
pub fn judge(
    skill: &mut Value,
    actor: &Value,
    target: &Value,
    context: &Value,
) -> Result<Value, SkillError> {
    let data = &skill["data"];
    let mut commands = Vec::new();
    let result = if data["type"] == 3 && num(skill, "coolDownTime")? == 0.0
        || truthy(&skill["isMissile"])
        || truthy(&skill["isShaking"])
        || truthy(&skill["isCallback"])
    {
        status("success")
    } else if truthy(&actor["buffs"]["singBuff"]) {
        status("singBuff")
    } else if context["nearestEmpty"].is_object() && context["nearestEmpty"]["y"] != actor["y"] {
        json!({"status":"not in empty Pos","emptyPos":context["nearestEmpty"]})
    } else {
        let distance =
            if num(actor, "publicCoolDownTime")? == 0.0 || truthy(&actor["buffs"]["singBuff"]) {
                num(data, "distance")?
            } else {
                num(&actor["initSkillData"], "distance")?
            };
        if target.is_object() && (num(actor, "x")? - num(target, "x")?).abs() > distance {
            json!({"status":"not in range","distance":distance})
        } else if num(actor, "publicCoolDownTime")? != 0.0 {
            status("not public cd")
        } else if num(skill, "coolDownTime")? > 0.0 {
            skill["isRateReset"] = json!(false);
            status("not cd")
        } else if num(actor, "mp")? < num(data, "mp")? {
            status("no enough mp")
        } else if ["manualSkillIds", "manualShipSkillIds"].iter().any(|key| {
            context[key]
                .as_array()
                .is_some_and(|a| a.contains(&skill["kindId"]))
        }) && (actor["teamId"] == 1 || truthy(&context["isPVP"]))
            && !truthy(&actor["isManual"])
        {
            if truthy(&context["isAuto"]) {
                commands.push(json!(["queueSkill", actor["teamId"], skill["kindId"]]));
            }
            status("is manual skill")
        } else if actor["initSkillId"] == skill["kindId"] && truthy(&actor["unInitAttack"]) {
            status("can't use init skill")
        } else if truthy(&actor["targetSilence"])
            && actor["targetUnAllowed"]
                .as_array()
                .is_some_and(|v| v.contains(&actor["curSkillId"]))
        {
            status("not cd")
        } else {
            let key = if let Some(s) = actor["curSkillId"].as_str() {
                s.to_string()
            } else {
                actor["curSkillId"].to_string()
            };
            if truthy(&actor["usedSkillIdMap"][key]) {
                status("not cd")
            } else if context["reviveIds"]
                .as_array()
                .is_some_and(|a| a.contains(&skill["kindId"]))
                && context["deadNonSummon"].as_i64().unwrap_or(0) == 0
            {
                status("not cd")
            } else {
                status("success")
            }
        }
    };
    Ok(json!({"result":result,"commands":commands}))
}
/// Advance skill wind-up. `random` is drawn only when the reset-rate rule runs.
pub fn shake(
    skill: &mut Value,
    actor: &mut Value,
    random: &mut impl FnMut() -> f64,
) -> Result<Value, SkillError> {
    let mut commands = Vec::new();
    let down = num(skill, "shakeDownTime")?;
    let shake = num(skill, "shakeTime")?;
    let result;
    if down == shake {
        skill["coolDownTime"] = skill["data"]["coolTime"].clone();
        if num(&skill["data"], "shakeTime")? == 0.0 {
            result = status("success")
        } else {
            skill["isShaking"] = json!(true);
            actor["shakeHitTimes"] = json!(0);
            if truthy(&skill["data"]["shakeBuffIds"]) {
                commands.push(json!([
                    "activateBuffs",
                    skill["data"]["shakeBuffIds"],
                    skill["data"],
                    skill["level"]
                ]));
            }
            result = status("shake")
        }
    } else if down > 0.0 {
        result = status("shaking")
    } else {
        actor["publicCoolDownTime"] = skill["data"]["publicCoolDownTime"].clone();
        let base = skill["data"]["shakeTime"].clone();
        skill["shakeTime"] = base.clone();
        skill["shakeDownTime"] = base;
        skill["isShaking"] = json!(false);
        let rate = skill["data"]["resetRate"].as_f64().unwrap_or(0.0);
        if !truthy(&skill["isMissile"])
            && !truthy(&skill["isRateReset"])
            && rate != 0.0
            && random() < rate
        {
            skill["coolDownTime"] = json!(0);
            actor["publicCoolDownTime"] = json!(1);
            actor["curSkillId"] = skill["kindId"].clone();
            actor["isManual"] = json!(false);
            commands.push(json!(["setCurSkill", skill["kindId"]]));
            skill["isRateReset"] = json!(true)
        }
        result = status("success")
    }
    Ok(json!({"result":result,"commands":commands}))
}
