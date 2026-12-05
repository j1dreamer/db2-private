//! Selected special-buff callbacks. Commands must be applied by the battle engine.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum SpecialError {
    Invalid,
    Unsupported,
}
fn num(v: &Value, key: &str) -> Result<f64, SpecialError> {
    v[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or(SpecialError::Invalid)
}
fn flag(v: &Value, key: &str) -> bool {
    match &v[key] {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|n| n != 0.0),
        Value::String(value) => !value.is_empty(),
        _ => true,
    }
}
/// Returns the commands emitted when the effect is applied; expiry is explicit.
pub fn apply(
    target: &mut Value,
    attacker: &mut Value,
    data: &Value,
    remove: bool,
) -> Result<Vec<Value>, SpecialError> {
    let effect = data["effect"].as_str().ok_or(SpecialError::Invalid)?;
    let e = &data["extra"];
    let mut t = target.clone();
    let mut a = attacker.clone();
    let mut out = Vec::new();
    match effect {
        "drag" => {
            let walk = num(&t, "walkSpeed")?;
            let speed = num(e, "walkSpeed")?;
            let x = num(&a, "x")?
                + num(e, "offsetX")?
                    * if num(&a, "x")? - num(&t, "x")? > 0.0 {
                        1.0
                    } else {
                        -1.0
                    };
            let y = num(&a, "y")?;
            t["drag"] = json!(true);
            t["walkSpeed"] = json!(speed);
            out.push(json!(["move", x, y, speed]));
            t["walkSpeed"] = json!(walk);
            if remove {
                t["drag"] = json!(false);
                out.push(json!(["attackerTargetNearest"]));
            }
        }
        "blink" => {
            let k = if flag(e, "isTargetOffset") { &t } else { &a };
            let f = if flag(e, "isTargetBlink") { &t } else { &a };
            let x = (num(k, "x")?
                + num(e, "offsetX")?
                    * if num(f, "x")? - num(k, "x")? > 0.0 {
                        1.0
                    } else {
                        -1.0
                    })
            .clamp(0.0, 1024.0);
            let y = num(k, "y")?;
            let who = if flag(e, "isTargetBlink") {
                &mut t
            } else {
                &mut a
            };
            who["x"] = json!(x);
            who["y"] = json!(y);
            out.push(json!([
                if flag(e, "isTargetBlink") {
                    "targetPosition"
                } else {
                    "attackerPosition"
                },
                x,
                y
            ]));
        }
        "useSkill" => out.push(json!(["setCurSkill", e["skillId"]])),
        "keepHpRateDmg" => {
            let hp = num(&t, "hp")?;
            let max = num(&t, "maxHp")?;
            if max == 0.0 {
                return Err(SpecialError::Invalid);
            }
            let threshold =
                num(e, "hpRate")? + e["growth"].as_f64().unwrap_or(0.0) * num(data, "skillLevel")?;
            if hp / max > threshold {
                out.push(json!([
                    "targetReduceHp",
                    hp - max * threshold,
                    true,
                    true,
                    data["skillData"],
                    a["entityId"]
                ]));
            }
        }
        "hpExchange" => {
            let diff = num(&t, "hp")? - num(&a, "hp")?;
            let amount = if diff > 0.0 { diff } else { 1.0 };
            out.push(json!(["attackerRecoverHp", amount, true, true]));
            out.push(json!([
                "targetReduceHp",
                amount,
                true,
                true,
                data["skillData"],
                a["entityId"]
            ]));
        }
        "unlockSkills" => {
            let skills = e["skillIds"].as_array().ok_or(SpecialError::Invalid)?;
            let level = data["skillLevel"].as_f64().ok_or(SpecialError::Invalid)?;
            for id in skills {
                out.push(json!(["addFightSkills", [{"parentSkillId":data["skillData"]["kindId"],"kindId":id,"level":level}]]));
                t["publicCoolDownTime"] = json!(0);
            }
            out.push(json!(["setCurSkill", skills.first()]));
        }
        "swap" => {
            let tx = num(&t, "x")?;
            let ty = num(&t, "y")?;
            let ax = num(&a, "x")?;
            let ay = num(&a, "y")?;
            a["x"] = json!(tx);
            a["y"] = json!(ty);
            out.push(json!(["attackerPosition", tx, ty]));
            a["swaped"] = json!(true);
            t["x"] = json!(ax);
            t["y"] = json!(ay);
            out.push(json!(["targetPosition", ax, ay]));
            if let Some(back) = e["backTime"]
                .as_f64()
                .filter(|v| *v != 0.0 && v.is_finite())
            {
                out.push(json!(["scheduleSwapBack", back * 1000.0, ax, ay]));
            }
            out.push(json!(["attackerTargetNearest"]));
        }
        "unDizziness" | "unSilence" | "unConfused" => {
            let (key, name) = match effect {
                "unDizziness" => ("unDizzinessRate", "dizziness"),
                "unSilence" => ("unSilenceRate", "silence"),
                _ => ("unConfusedRate", "confused"),
            };
            let v = num(&t, key)?;
            t[key] = json!(v + 1.0);
            out.push(json!(["removeAllEffectBuff", name]));
            if remove {
                t[key] = json!(v);
            }
        }
        _ => return Err(SpecialError::Unsupported),
    }
    *target = t;
    *attacker = a;
    Ok(out)
}
