//! Individual combat AI decision nodes. Movement and attack effects are emitted
//! as commands for the eventual battle state machine.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum AiError {
    Invalid,
}
fn flag(v: &Value, k: &str) -> bool {
    crate::combat_truth::truth(&v[k])
}
fn number(v: &Value, k: &str) -> Result<f64, AiError> {
    v[k].as_f64().ok_or(AiError::Invalid)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn stop(actions: &mut Vec<Value>) {
    actions.push(json!(["stop"]));
}
fn skill(c: &mut Value, id: Value, actions: &mut Vec<Value>) {
    c["curSkillId"] = id.clone();
    c["isManual"] = json!(false);
    actions.push(json!(["setCurSkill", id]));
}
fn nearest(c: &mut Value, nearest: &Value, actions: &mut Vec<Value>) {
    c["targetId"] = nearest.clone();
    actions.push(json!(["setTargetNearest", nearest]));
}
fn get_target<'a>(target: &'a Value, board: &Value) -> Option<&'a Value> {
    if target.is_object() && target["entityId"] == board["curTargetId"] {
        Some(target)
    } else {
        None
    }
}
/// Returns 0=success, 1=failure, 2=wait, matching the recovered behavior tree.
pub fn decide(
    mode: &str,
    c: &mut Value,
    board: &mut Value,
    target: &Value,
    outcome: &Value,
    nearest_target: &Value,
    debug_skill: i64,
    max_move_y: f64,
) -> Result<Value, AiError> {
    let mut c0 = c.clone();
    let mut b = board.clone();
    let mut actions = Vec::new();
    let target = get_target(target, &b);
    let result = match mode {
        "attack" => {
            if target.is_none() || flag(&c0, "unAttack") || !truthy(&c0["targetId"]) {
                1
            } else {
                if flag(&c0, "tail1Silence")
                    && !c0["tailAllowed"]
                        .as_array()
                        .is_some_and(|a| a.contains(&c0["curSkillId"]))
                {
                    let init = c0["initSkillId"].clone();
                    skill(&mut c0, init, &mut actions)
                }
                if flag(&c0, "silence") {
                    let init = c0["initSkillId"].clone();
                    skill(&mut c0, init, &mut actions)
                }
                stop(&mut actions);
                actions.push(json!(["attack", target.unwrap()["entityId"]]));
                if let Some(t) = outcome.get("targetAfter") {
                    c0["targetId"] = t.clone()
                }
                let status = outcome["status"].as_str().ok_or(AiError::Invalid)?;
                let ok = ["attack", "missile", "summon", "convert", "buff", "singBuff"]
                    .contains(&status);
                if !ok && b["curTargetId"] != c0["targetId"] {
                    actions.push(json!(["interruptSkill"]));
                    1
                } else if status == "shake" {
                    b["selectSkillIdx"] = json!(0);
                    2
                } else if ["shaking", "not public cd", "singBuff"].contains(&status) {
                    2
                } else if [
                    "not cd",
                    "no enough mp",
                    "is manual skill",
                    "no skill",
                    "can't use init skill",
                ]
                .contains(&status)
                {
                    let mut idx = b["selectSkillIdx"].as_u64().ok_or(AiError::Invalid)? as usize;
                    let list = c0["fightSkillList"].as_array().ok_or(AiError::Invalid)?;
                    while idx < 20 {
                        let next = list.get(idx);
                        if next.is_some_and(|v| {
                            !v.is_null()
                                && v["data"]["type"] != 3
                                && v["kindId"] != c0["initSkillId"]
                        }) {
                            break;
                        }
                        idx += 1;
                    }
                    let next = list
                        .get(idx)
                        .filter(|v| !v.is_null())
                        .map(|v| v["kindId"].clone());
                    if let Some(next) = next {
                        skill(&mut c0, next, &mut actions);
                        b["selectSkillIdx"] = json!(idx + 1)
                    } else {
                        let init = c0["initSkillId"].clone();
                        skill(&mut c0, init, &mut actions);
                        b["selectSkillIdx"] = json!(0)
                    }
                    if debug_skill != -1 && c0["type"] == "role" {
                        let id = c0["fightSkillList"]
                            .get(debug_skill as usize)
                            .ok_or(AiError::Invalid)?["kindId"]
                            .clone();
                        skill(&mut c0, id, &mut actions)
                    }
                    2
                } else if ok {
                    skill(&mut c0, json!(0), &mut actions);
                    0
                } else if status == "not in range" {
                    b["toTargetMoved"] = json!(false);
                    b["distanceLimit"] = outcome["distance"].clone();
                    1
                } else if status == "not in empty Pos" {
                    b["toEmptyPosMoved"] = json!(false);
                    b["tempPosY"] = c0["y"].clone();
                    b["emptyPos"] = outcome["emptyPos"].clone();
                    1
                } else {
                    0
                }
            }
        }
        "moveTarget" => {
            if flag(&c0, "isReAttack") {
                c0["isReAttack"] = json!(false);
                stop(&mut actions);
                1
            } else if flag(&c0, "drag") || flag(&c0, "repeled") || flag(&c0, "terror") {
                1
            } else {
                nearest(&mut c0, nearest_target, &mut actions);
                if target.is_none() || flag(&c0, "unMove") {
                    stop(&mut actions);
                    1
                } else if truthy(&b["emptyPos"]) {
                    0
                } else {
                    let target = target.unwrap();
                    let x = number(&c0, "x")?;
                    let y = number(&c0, "y")?;
                    let tx = number(target, "x")?;
                    let ty = number(target, "y")?;
                    let limit = number(&b, "distanceLimit")?;
                    if (x - tx).abs() <= limit {
                        stop(&mut actions);
                        0
                    } else if b["curTargetId"] != c0["targetId"] {
                        stop(&mut actions);
                        1
                    } else {
                        if flag(&b, "toTargetMoved") {
                            if b["targetPos"].is_object()
                                && (b["targetPos"]["x"] != target["x"]
                                    || b["targetPos"]["y"] != target["y"])
                            {
                                let old = number(&b["targetPos"], "x")?;
                                if (x - tx).abs() > (x - old).abs() {
                                    b["targetPos"]["x"] = json!(tx);
                                    b["targetPos"]["y"] = json!(ty);
                                    actions.push(json!(["move", tx, ty]));
                                }
                            }
                        } else {
                            let new_y = if (ty - y).abs() < max_move_y { y } else { ty };
                            actions.push(json!(["move", tx, new_y]));
                            b["targetPos"] = json!({"x":tx,"y":new_y});
                            b["toTargetMoved"] = json!(true);
                        }
                        2
                    }
                }
            }
        }
        "moveEmpty" => {
            if flag(&c0, "repeled")
                || flag(&c0, "drag")
                || flag(&c0, "swaped")
                || flag(&c0, "terror")
            {
                b["emptyPos"] = Value::Null;
            }
            if !truthy(&b["emptyPos"]) {
                0
            } else {
                let a = &b["emptyPos"];
                let y = number(a, "y")?;
                let x = number(a, "x")?;
                if (number(&b, "tempPosY")? - y) * (number(&c0, "y")? - y) <= 0.0 {
                    b["emptyPos"] = Value::Null;
                    stop(&mut actions);
                    0
                } else {
                    if !flag(&b, "toEmptyPosMoved") {
                        actions.push(json!(["move", x, y]));
                        b["toEmptyPosMoved"] = json!(true)
                    }
                    2
                }
            }
        }
        _ => return Err(AiError::Invalid),
    };
    *c = c0;
    *board = b;
    Ok(json!({"result":result,"actions":actions}))
}
