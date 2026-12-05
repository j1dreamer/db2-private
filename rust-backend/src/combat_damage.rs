//! Narrow, fail-closed port of ordinary HP damage. Advanced buffs, boss bars,
//! revives and damage-interrupt logic still require the full battle engine.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum DamageError {
    Invalid,
    Unsupported,
}
fn n(v: &Value, k: &str) -> Result<f64, DamageError> {
    v[k].as_f64()
        .filter(|x| x.is_finite())
        .ok_or(DamageError::Invalid)
}
pub fn apply(
    c: &mut Value,
    amount: f64,
    show: bool,
    word: bool,
    skill: &Value,
    auto: bool,
) -> Result<Vec<Value>, DamageError> {
    if !amount.is_finite() {
        return Err(DamageError::Invalid);
    }
    if crate::combat_truth::truth(&c["died"]) || amount == 0.0 {
        return Ok(Vec::new());
    }
    let max = n(c, "maxHp")?;
    if max <= 0.0 {
        return Err(DamageError::Invalid);
    }
    // Do not silently skip effect, boss, revival, debug, or interrupt behaviour.
    if c["curLevelHp"].as_f64().unwrap_or(0.0) != 0.0
        || !c["reviveMaxHpRateBuff"].is_null()
        || c["buffs"].as_object().is_none_or(|b| !b.is_empty())
        || skill["killBuffIds"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || ((show && word) || !show) && amount > max * 0.1
    {
        return Err(DamageError::Unsupported);
    }
    let mut copy = c.clone();
    let mut events = Vec::new();
    let hp = n(&copy, "hp")? - amount;
    copy["shakeHitTimes"] = json!(n(&copy, "shakeHitTimes")? + 1.0);
    copy["hp"] = json!(hp);
    copy["hpPct"] = json!((hp / max * 100.0).max(0.0));
    if let Some(map) = copy["reduceHpTriggerMap"].as_object() {
        for key in map.keys() {
            events.push(json!(["hpTrigger", key, -amount, copy["hpPct"]]));
        }
    }
    if hp <= 0.0 {
        copy["hp"] = json!(0);
        copy["died"] = json!(true);
    }
    if show {
        events.push(json!(["hpPct", amount, false, word, skill["kindId"]]));
    }
    if !crate::combat_truth::truth(&skill["isNoIncHitMp"]) {
        let gain = (amount / max * 1000.0).ceil();
        let result =
            crate::combat_character::apply(&mut copy, "recoverMp", gain, false, false, auto)
                .map_err(|_| DamageError::Invalid)?;
        for ev in result["actions"].as_array().ok_or(DamageError::Invalid)? {
            let mut ev = ev.clone();
            if ev[0] == "setMp" {
                let a = ev.as_array_mut().ok_or(DamageError::Invalid)?;
                a[3] = Value::Null;
                a.pop();
            }
            events.push(ev);
        }
    }
    *c = copy;
    Ok(events)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn advanced_buff_or_interrupt_is_rejected_without_mutation() {
        let original = json!({"hp":100,"maxHp":100,"buffs":{"shield":{}},"shakeHitTimes":0});
        let mut actor = original.clone();
        assert!(matches!(
            apply(&mut actor, 1.0, true, true, &json!({}), false),
            Err(DamageError::Unsupported)
        ));
        assert_eq!(actor, original);
        let mut actor = json!({"hp":100,"maxHp":100,"buffs":{},"shakeHitTimes":0});
        let before = actor.clone();
        assert!(matches!(
            apply(&mut actor, 11.0, true, true, &json!({}), false),
            Err(DamageError::Unsupported)
        ));
        assert_eq!(actor, before);
    }
}
