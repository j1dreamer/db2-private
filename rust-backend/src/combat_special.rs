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
    v[key].as_bool().unwrap_or(false)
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
