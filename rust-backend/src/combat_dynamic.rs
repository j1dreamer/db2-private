//! Periodic damage effect calculation. Returned commands must be applied in
//! order by the battle engine, which remains responsible for death triggers.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum DynamicError {
    Invalid,
    Unsupported,
}
fn num(v: &Value, k: &str) -> Result<f64, DynamicError> {
    v[k].as_f64()
        .filter(|v| v.is_finite())
        .ok_or(DynamicError::Invalid)
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// Compute one dynamic damage tick. The engine must run returned HP commands
/// before evaluating deaths, kill triggers and damage accounting.
pub fn damage_tick_with(
    target: &mut Value,
    attacker: &Value,
    buff: &Value,
    battle: &str,
    random: &mut impl FnMut() -> f64,
) -> Result<Value, DynamicError> {
    if target["entityId"] == attacker["entityId"] || truth(&attacker["attacker"]) {
        return Err(DynamicError::Unsupported);
    }
    let mut a = target.clone();
    let extra = &buff["extra"];
    let growth = extra["growth"].as_f64().unwrap_or(0.0) * num(buff, "skillLevel")?;
    let cap = num(&a, "hitMaxHpRate")?;
    let mut n;
    if !extra["hpRate"].is_null() {
        let mut rate = num(extra, "hpRate")? + growth;
        if cap != 0.0 && rate > cap {
            rate = cap
        }
        n = num(&a, "hp")? * rate;
    } else if !extra["maxHpRate"].is_null() {
        let mut rate = num(extra, "maxHpRate")? + growth;
        if cap != 0.0 && rate > cap {
            rate = cap
        }
        n = num(&a, "maxHp")? * rate;
    } else if !extra["atk2HpRate"].is_null() {
        n = num(attacker, "attackValue")? * num(extra, "atk2HpRate")?;
    } else if !extra["dmg"].is_null() {
        n = num(extra, "dmg")? + growth;
    } else if truth(&extra["lostHp2HpRate"]) {
        n = (num(&a, "maxHp")? - num(&a, "hp")?) * num(extra, "lostHp2HpRate")?;
    } else {
        n = 0.0
    }
    if truth(&extra["maxDmg"]) {
        let max = num(extra, "maxDmg")?;
        if n > max {
            n = max
        }
    }
    let show = truth(&extra["isShow"]);
    let invincible = truth(&a["invincible"])
        && !truth(&extra["ignoreInvincible"])
        && !truth(&buff["skillData"]["isMustHit"])
        && !truth(&extra["isMustHit"]);
    let mut commands = Vec::new();
    if n > 0.0 && !invincible {
        if truth(&a["singleBoss"]) {
            return Ok(json!({"commands":commands}));
        }
        let original = n;
        let mut hit = num(&a, "hitDmgRate")?;
        if let Some(effect) = a["buffs"]["hitDmgRate"].as_array().and_then(|a| a.first()) {
            let cond = num(&effect["data"]["extra"], "ifVal")?;
            let value = num(&effect["data"]["extra"], "val")? + num(effect, "growthVal")?;
            let ratio = n / num(&a, "maxHp")?;
            if cond < 0.0 && ratio < cond.abs() || cond >= 0.0 && ratio > cond.abs() {
                hit -= value
            }
        }
        if !truth(&extra["isSkipRedHitDmg"]) {
            hit -= num(&a, "redHitDmgRate")? + num(&a, "redHitPctDmgRate")?
        }
        if hit < 0.0 {
            hit = 0.0
        }
        n *= hit;
        if !truth(&extra["isMustHit"]) {
            let roll = random();
            let result = crate::combat_formula::rebound(
                attacker,
                &a,
                n,
                original,
                battle,
                truth(&extra["ignoreInvincible"]),
                roll,
            )
            .map_err(|_| DynamicError::Invalid)?;
            n = num(&result, "damage")?;
            let reflected = num(&result, "reboundDmg")?;
            let used = num(&result, "addReboundDmg")?;
            crate::combat_formula::reduce_shield(&mut a, "reboundDmgHp", used)
                .map_err(|_| DynamicError::Invalid)?;
            commands.push(json!([
                "reduceHp",
                attacker["entityId"],
                reflected,
                true,
                true,
                null,
                a["entityId"]
            ]));
        }
        if truth(&extra["save"]) {
            let min = num(&a, "maxHp")? * num(extra, "save")?;
            if num(&a, "hp")? - n < min {
                n = num(&a, "hp")? - min.floor();
            }
        }
        if n < 0.0 {
            n = 0.0
        }
        if truth(&extra["dmg"]) && truth(&extra["isKeep"]) {
            n = num(extra, "dmg")?;
        }
        if !(random() < num(&a, "skipHitRate")?) {
            commands.push(json!([
                "reduceHp",
                a["entityId"],
                n,
                true,
                show,
                if show {
                    buff["skillData"].clone()
                } else {
                    Value::Null
                },
                attacker["entityId"]
            ]));
        }
    }
    if n < 0.0 {
        if !truth(&a["recoverHpSilence"]) && !truth(&a["recoverHpBeDmg"]) {
            commands.push(json!(["recoverHp", a["entityId"], n.abs(), true, show]));
        }
        if truth(&a["recoverHpBeDmg"]) {
            commands.push(json!([
                "reduceHp",
                a["entityId"],
                n,
                true,
                show,
                if show {
                    buff["skillData"].clone()
                } else {
                    Value::Null
                },
                attacker["entityId"]
            ]));
        }
    }
    *target = a;
    Ok(json!({"commands":commands}))
}
