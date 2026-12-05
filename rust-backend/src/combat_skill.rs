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

/// Select skill targets using trusted area entities and the engine RNG. A draw
/// is bounded to avoid a malformed battle state causing an infinite retry.
pub fn targets_with(
    skill: &mut Value,
    actor: &Value,
    initial: &Value,
    entities: &Value,
    mut random: impl FnMut(usize) -> usize,
) -> Result<Vec<Value>, SkillError> {
    let data = skill["data"].clone();
    let typ = data["targetType"]
        .as_i64()
        .filter(|v| (1..=8).contains(v))
        .ok_or(SkillError::Invalid)?;
    let count = data["targetCount"]
        .as_u64()
        .filter(|v| *v <= 100)
        .ok_or(SkillError::Invalid)? as usize;
    let same = truthy(&data["isSameTeam"]);
    let missile = truthy(&skill["isMissile"]);
    let mut target = if same && !missile {
        actor.clone()
    } else {
        initial.clone()
    };
    let team = if same {
        actor["teamId"].clone()
    } else {
        let t = actor["teamId"].as_i64().ok_or(SkillError::Invalid)?;
        let opponent = if t == 1 { 2 } else { 1 };
        json!(if truthy(&actor["confused"]) {
            if opponent == 1 {
                2
            } else {
                1
            }
        } else {
            opponent
        })
    };
    let mut out: Vec<Value> = Vec::new();
    let mut skip = json!({});
    if truthy(&data["isNoSelf"]) {
        let id = actor["entityId"].to_string();
        let id = actor["entityId"].as_str().unwrap_or(&id);
        skip[id] = json!(true);
    }
    match typ {
        1 => {
            if count == 1 {
                out.push(target.clone())
            }
        }
        2 | 3 | 6 | 7 | 8 => {
            if typ == 3 {
                let all = crate::combat_target::lookup(entities, &json!({"teamId":team}))
                    .map_err(|_| SkillError::Invalid)?;
                let available =
                    crate::combat_target::lookup(entities, &json!({"teamId":team,"isShip":null}))
                        .map_err(|_| SkillError::Invalid)?
                        .len();
                let mut i = 0usize;
                let mut attempts = 0usize;
                while i < count {
                    attempts += 1;
                    if attempts > 10000 || all.is_empty() {
                        return Err(SkillError::Invalid);
                    }
                    let idx = random(all.len());
                    let selected = all.get(idx).ok_or(SkillError::Invalid)?;
                    let duplicate = out.iter().any(|e| e["entityId"] == selected["entityId"]);
                    if duplicate || truthy(&selected["isShip"]) {
                        if available > out.len() {
                            continue;
                        }
                    } else {
                        out.push(selected.clone())
                    }
                    i += 1;
                }
            } else {
                let mode = if typ == 2 || typ == 6 { "min" } else { "max" };
                let field = if typ == 6 || typ == 8 {
                    "mpPct"
                } else {
                    "hpPct"
                };
                for _ in 0..count {
                    let selected =
                        crate::combat_target::estimate(entities, &team, mode, field, &skip, same)
                            .map_err(|_| SkillError::Invalid)?;
                    if let Some(e) = selected {
                        if !out.iter().any(|v| v["entityId"] == e["entityId"])
                            && !truthy(&e["isShip"])
                        {
                            let id = e["entityId"].to_string();
                            let id = e["entityId"].as_str().unwrap_or(&id);
                            skip[id] = json!(true);
                            out.push(e)
                        }
                    }
                }
            }
        }
        4 | 5 => {
            let mode = if typ == 5 { "max" } else { "min" };
            for _ in 0..count {
                let selected =
                    crate::combat_target::distance_estimate(entities, &team, actor, &skip, mode)
                        .map_err(|_| SkillError::Invalid)?;
                if let Some(e) = selected {
                    if !out.iter().any(|v| v["entityId"] == e["entityId"]) && !truthy(&e["isShip"])
                    {
                        let id = e["entityId"].to_string();
                        let id = e["entityId"].as_str().unwrap_or(&id);
                        skip[id] = json!(true);
                        out.push(e)
                    }
                }
            }
        }
        _ => return Err(SkillError::Invalid),
    }
    if out.len() == 1 {
        target = out[0].clone();
        if target.is_null() {
            return Ok(Vec::new());
        }
    }
    let ax = num(actor, "x")?;
    let ay = num(actor, "y")?;
    let tx = num(&target, "x")?;
    let ty = num(&target, "y")?;
    let offset = num(&data, "offsetDistance")?
        * (if ax - tx > 0.0 { -1.0 } else { 1.0 })
        * (if truthy(&data["isTargetOffset"]) {
            -1.0
        } else {
            1.0
        });
    let position = if truthy(&skill["position"]) {
        skill["position"].clone()
    } else if truthy(&data["isTargetOffset"]) {
        json!({"x":tx+offset,"y":ty})
    } else {
        json!({"x":ax+offset,"y":ay})
    };
    skill["position"] = position.clone();
    if typ == 1 && count != 1 {
        let options = json!({"isLine":data["isLine"],"direction":if tx-ax>0.0{"right"}else{"left"},"pos":position,"teamId":team,"range":data["range"],"targetCount":count});
        out = crate::combat_target::by_position(entities, &options)
            .map_err(|_| SkillError::Invalid)?;
    }
    out.retain(|e| !truthy(&e["isShip"]));
    Ok(out)
}

/// Evaluate the original dodge test for a non-healing hit against another
/// character. The engine draws once even for skills marked guaranteed hit.
pub fn is_miss_with(
    attacker: &Value,
    defender: &Value,
    skill: &Value,
    expect_dodge: f64,
    random: &mut impl FnMut() -> f64,
) -> Result<bool, SkillError> {
    if !expect_dodge.is_finite() {
        return Err(SkillError::Invalid);
    }
    let dodge = num(defender, "dodge")?;
    let raw = (dodge - 0.9 * expect_dodge) / (dodge + 0.1 * expect_dodge + 10.0);
    let bounded = if raw < 0.0 {
        0.0
    } else if raw > 0.1 {
        0.1
    } else {
        raw
    };
    let rate = bounded + num(defender, "dodgeRate")? + num(defender, "extraDodgeRate")?
        - num(attacker, "atkIgnoreDodgeRate")?;
    let miss = 1.0
        - ((num(attacker, "hit")? + num(&skill["data"], "extraHit")?) / 100.0
            + num(attacker, "hitRate")?
            + num(attacker, "addHitRate")?
            - rate);
    let roll = random();
    Ok(roll < miss && !truthy(&skill["data"]["isMustHit"]))
}
