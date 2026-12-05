//! Restricted integration of buff activation with status lifecycle. Other buff
//! types and nested callbacks remain the responsibility of the battle engine.
use crate::{combat_activate::ActivationSequence, combat_status::StatusEffects};
use serde_json::{json, Value};
#[derive(Debug)]
pub enum StatusActivationError {
    Invalid,
    Unsupported,
    Activation,
    Status,
}
#[derive(Clone)]
pub struct StatusBattle {
    pub target: StatusEffects,
    pub attacker: StatusEffects,
    pub next_id: u64,
    target_id: Option<Value>,
    attacker_id: Option<Value>,
}
impl Default for StatusBattle {
    fn default() -> Self {
        Self::new()
    }
}
impl StatusBattle {
    pub fn new() -> Self {
        Self {
            target: StatusEffects::default(),
            attacker: StatusEffects::default(),
            next_id: 1,
            target_id: None,
            attacker_id: None,
        }
    }
    /// Executes status-only activations atomically. The supplied random values are
    /// used in sequence; callbacks requiring further activations are unsupported.
    pub fn activate(
        &mut self,
        target: &mut Value,
        attacker: &mut Value,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, StatusActivationError> {
        if target["entityId"].is_null()
            || attacker["entityId"].is_null()
            || target["entityId"] == attacker["entityId"]
        {
            return Err(StatusActivationError::Invalid);
        }
        if self
            .target_id
            .as_ref()
            .is_some_and(|id| *id != target["entityId"])
            || self
                .attacker_id
                .as_ref()
                .is_some_and(|id| *id != attacker["entityId"])
        {
            return Err(StatusActivationError::Invalid);
        }
        if defs.iter().any(|d| {
            d["type"] != json!(1)
                || crate::combat_truth::truth(&d["extra"]["useActivateIds"])
                || crate::combat_truth::truth(&d["extra"]["clearActivateIds"])
        }) {
            return Err(StatusActivationError::Unsupported);
        }
        let mut state = self.clone();
        state.target_id = Some(target["entityId"].clone());
        state.attacker_id = Some(attacker["entityId"].clone());
        let mut t = target.clone();
        let mut a = attacker.clone();
        let mut seq =
            ActivationSequence::new(t.clone(), a.clone(), defs, skill, level, state.next_id)
                .map_err(|_| StatusActivationError::Activation)?;
        let mut events = Vec::new();
        let mut n = 0;
        while !seq.is_done() {
            let roll = if seq
                .needs_roll()
                .map_err(|_| StatusActivationError::Activation)?
            {
                let r = *rolls.get(n).ok_or(StatusActivationError::Invalid)?;
                n += 1;
                Some(r)
            } else {
                None
            };
            if let Some(cmd) = seq
                .step(roll)
                .map_err(|_| StatusActivationError::Activation)?
            {
                let id = cmd[1].as_u64().ok_or(StatusActivationError::Invalid)?;
                let mut actions = Vec::new();
                let owner = &cmd[2];
                if *owner == t["entityId"] {
                    state
                        .target
                        .apply_assigned(&mut t, &cmd[4], id, &mut actions)
                        .map_err(|_| StatusActivationError::Status)?;
                } else if *owner == a["entityId"] {
                    state
                        .attacker
                        .apply_assigned(&mut a, &cmd[4], id, &mut actions)
                        .map_err(|_| StatusActivationError::Status)?;
                } else {
                    return Err(StatusActivationError::Invalid);
                }
                for action in actions {
                    events.push(json!([owner, action]));
                }
            }
        }
        let result = seq
            .finish()
            .map_err(|_| StatusActivationError::Activation)?;
        state.next_id = result["nextId"]
            .as_u64()
            .ok_or(StatusActivationError::Invalid)?;
        *self = state;
        *target = t;
        *attacker = a;
        Ok(
            json!({"recipient":result["recipient"],"buffInfos":result["buffInfos"],"events":events,"rollsUsed":n}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status(id: i64, name: &str, attacker: i64, hit: f64) -> Value {
        json!({"type":1,"kindId":id,"effect":name,"effectId":0,"wordId":0,"isAttacker":attacker,"hitRate":hit,"timeout":2,"overlapTimes":1,"extra":{"status":name}})
    }
    #[test]
    fn applies_statuses_with_global_ids_and_redirect() {
        let mut state = StatusBattle::new();
        let mut t = json!({"entityId":1});
        let mut a = json!({"entityId":2});
        let defs = vec![
            status(1, "dizziness", 0, 0.0),
            status(2, "invincible", 1, 0.5),
            status(3, "silence", 0, 0.0),
        ];
        let out = state
            .activate(&mut t, &mut a, defs, json!({}), json!(1), &[0.9])
            .unwrap();
        assert_eq!(t["dizziness"], true);
        assert_eq!(t["silence"], true);
        assert!(a.get("invincible").is_none());
        assert_eq!(state.next_id, 4);
        assert_eq!(out["buffInfos"]["1"][1]["buffId"], 3);
    }
    #[test]
    fn unsupported_or_invalid_activation_is_atomic() {
        let mut state = StatusBattle::new();
        let mut t = json!({"entityId":1});
        let mut a = json!({"entityId":2});
        let before = (t.clone(), a.clone());
        let defs = vec![status(1, "dizziness", 0, 0.0), status(2, "repeled", 0, 0.0)];
        assert!(state
            .activate(&mut t, &mut a, defs, json!({}), json!(1), &[])
            .is_err());
        assert_eq!((t, a), before);
        assert_eq!(state.next_id, 1);
    }
}
