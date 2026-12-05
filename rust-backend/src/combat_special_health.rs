//! Apply health-related special effects through the Rust character transitions.
//! Advanced buff/death interactions remain outside this limited integration.
use crate::{combat_character, combat_damage, combat_special};
use serde_json::Value;
#[derive(Debug)]
pub enum SpecialHealthError {
    Invalid,
    Unsupported,
    Special,
    Character,
    Damage,
}
pub fn apply(
    target: &mut Value,
    attacker: &mut Value,
    data: &Value,
    auto: bool,
) -> Result<Vec<Value>, SpecialHealthError> {
    if !matches!(
        data["effect"].as_str(),
        Some("hpExchange" | "keepHpRateDmg")
    ) || target["entityId"].is_null()
        || attacker["entityId"].is_null()
        || target["entityId"] == attacker["entityId"]
    {
        return Err(SpecialHealthError::Unsupported);
    }
    let mut t = target.clone();
    let mut a = attacker.clone();
    let commands = combat_special::apply(&mut t, &mut a, data, false)
        .map_err(|_| SpecialHealthError::Special)?;
    let mut events = Vec::new();
    for command in commands {
        let op = command[0].as_str().ok_or(SpecialHealthError::Invalid)?;
        let amount = command[1].as_f64().ok_or(SpecialHealthError::Invalid)?;
        match op {
            "attackerRecoverHp" => {
                let result = combat_character::apply(&mut a, "recoverHp", amount, true, true, auto)
                    .map_err(|_| SpecialHealthError::Character)?;
                let actions = result["actions"]
                    .as_array()
                    .ok_or(SpecialHealthError::Invalid)?;
                if actions.iter().any(|x| x[0] == "reduceHp") {
                    return Err(SpecialHealthError::Unsupported);
                }
                events.extend(actions.iter().cloned());
            }
            "targetReduceHp" => {
                let damage = combat_damage::apply(&mut t, amount, true, true, &command[4], auto)
                    .map_err(|_| SpecialHealthError::Damage)?;
                events.extend(damage);
            }
            _ => return Err(SpecialHealthError::Unsupported),
        }
    }
    *target = t;
    *attacker = a;
    Ok(events)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn actor(id: i64, hp: i64) -> Value {
        json!({"entityId":id,"hp":hp,"maxHp":100,"hpPct":hp,"died":false,"shakeHitTimes":0,"buffs":{},"reduceHpTriggerMap":{},"mp":0,"maxMp":100,"mpPct":0,"addMpRecoverRate":0,"type":"role","mpSkillId":0,"isSummon":false,"teamId":1,"recoverHpRate":1,"addHpRecoverRate":0,"addRecoverHpRedHitDmgRate":0})
    }
    #[test]
    fn exchanges_health_and_updates_energy() {
        let mut t = actor(1, 55);
        let mut a = actor(2, 50);
        let data =
            json!({"effect":"hpExchange","skillLevel":1,"skillData":{"kindId":12},"extra":{}});
        let events = apply(&mut t, &mut a, &data, false).unwrap();
        assert_eq!(t["hp"], 50.0);
        assert_eq!(a["hp"], 55.0);
        assert_eq!(t["mp"], 50.0);
        assert_eq!(events.len(), 3);
    }
    #[test]
    fn rejects_complex_damage_atomically() {
        let mut t = actor(1, 80);
        let mut a = actor(2, 50);
        let before = (t.clone(), a.clone());
        let data =
            json!({"effect":"hpExchange","skillLevel":1,"skillData":{"kindId":12},"extra":{}});
        assert!(apply(&mut t, &mut a, &data, false).is_err());
        assert_eq!((t, a), before);
    }
}
