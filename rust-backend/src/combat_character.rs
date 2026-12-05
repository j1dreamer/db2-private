//! Core character resource transitions. Skill execution and damage-trigger buffs
//! remain the responsibility of the unfinished battle engine.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum CharacterError {
    Invalid,
}
fn num(v: &Value, k: &str) -> Result<f64, CharacterError> {
    v[k].as_f64()
        .filter(|v| v.is_finite())
        .ok_or(CharacterError::Invalid)
}
fn flag(v: &Value, k: &str) -> bool {
    crate::combat_truth::truth(&v[k])
}
fn hp_pct(c: &mut Value) -> Result<(), CharacterError> {
    let max = num(c, "maxHp")?;
    if max == 0.0 {
        return Err(CharacterError::Invalid);
    }
    c["hpPct"] = json!((num(c, "hp")? / max * 100.0).max(0.0));
    Ok(())
}
fn mp_pct(c: &mut Value) -> Result<(), CharacterError> {
    let max = num(c, "maxMp")?;
    if max == 0.0 {
        return Err(CharacterError::Invalid);
    }
    c["mpPct"] = json!((num(c, "mp")? / max * 100.0).floor().max(0.0));
    Ok(())
}
/// The returned commands represent callbacks for the future battle engine.
pub fn apply(
    c: &mut Value,
    op: &str,
    amount: f64,
    show: bool,
    word: bool,
    auto: bool,
) -> Result<Value, CharacterError> {
    if !amount.is_finite() {
        return Err(CharacterError::Invalid);
    }
    let mut copy = c.clone();
    let mut actions = Vec::new();
    let mut result = Value::Null;
    match op {
        "recoverHp" => {
            if flag(&copy, "unRecoverHp") {
                result = json!(0)
            } else if flag(&copy, "recoverHp2Dmg") {
                actions.push(json!(["reduceHp", amount, true, true]));
                result = json!(0)
            } else {
                let heal = amount
                    * (num(&copy, "recoverHpRate")?
                        + num(&copy, "addHpRecoverRate")?
                        + num(&copy, "addRecoverHpRedHitDmgRate")?);
                let hp = num(&copy, "hp")?;
                let max = num(&copy, "maxHp")?;
                if hp < max {
                    copy["hp"] = json!((hp + heal).min(max))
                }
                hp_pct(&mut copy)?;
                if let Some(triggers) = copy["reduceHpTriggerMap"].as_object() {
                    for key in triggers.keys() {
                        actions.push(json!(["hpTrigger", key, heal, copy["hpPct"]]));
                    }
                }
                if show {
                    actions.push(json!(["hpPct", heal, true, word]));
                }
                result = json!(heal);
            }
        }
        "recoverMp" => {
            if amount != 0.0 && copy["type"] != "missile" && !flag(&copy, "unRecoverMp") {
                let gain = amount * (1.0 + num(&copy, "addMpRecoverRate")?);
                let mp = num(&copy, "mp")?;
                let max = num(&copy, "maxMp")?;
                let skill = copy["mpSkillId"].as_i64().unwrap_or(0);
                if mp < max {
                    let next = mp + gain;
                    if next >= max {
                        copy["mp"] = json!(max);
                        if skill != 0 {
                            actions.push(json!(["setCurSkill", skill]));
                        }
                    } else {
                        copy["mp"] = json!(next)
                    }
                }
                if auto && num(&copy, "mp")? == max && !flag(&copy, "isSummon") && skill != 0 {
                    if flag(
                        &copy["fightSkills"][skill.to_string()]["data"],
                        "autoClearControl",
                    ) {
                        actions.push(json!(["autoClearControl"]));
                    }
                    actions.push(json!(["queueSkill", copy["teamId"], skill]));
                }
                mp_pct(&mut copy)?;
                if !flag(&copy, "isSummon") {
                    actions.push(json!(["setMp", copy["mp"], gain, show, word]));
                }
            }
        }
        "reduceMp" => {
            if amount != 0.0 && copy["type"] != "missile" {
                let mut mp = num(&copy, "mp")? - amount;
                if mp <= 0.0 {
                    mp = 0.0
                }
                let keep = num(&copy, "keepMp")?;
                if mp <= keep {
                    mp = keep
                }
                copy["mp"] = json!(mp);
                mp_pct(&mut copy)?;
                if !flag(&copy, "isSummon") {
                    actions.push(json!(["setMp", mp, -amount, show]));
                }
            }
        }
        _ => return Err(CharacterError::Invalid),
    }
    *c = copy;
    Ok(json!({"result":result,"actions":actions}))
}
