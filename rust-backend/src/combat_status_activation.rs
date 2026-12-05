//! Restricted status activation across a battle's entities. Other buff types,
//! nested activations, and scheduler dispatch require the full battle engine.
use crate::{combat_activate::ActivationSequence, combat_status::StatusEffects};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
#[derive(Debug)]
pub enum StatusActivationError {
    Invalid,
    Unsupported,
    Activation,
    Status,
}
#[derive(Clone)]
pub struct StatusBattle {
    effects: HashMap<i64, StatusEffects>,
    pub next_id: u64,
}
impl Default for StatusBattle {
    fn default() -> Self {
        Self::new()
    }
}
fn index(entities: &[Value], id: i64) -> Result<usize, StatusActivationError> {
    let mut found = entities
        .iter()
        .enumerate()
        .filter(|(_, c)| c["entityId"].as_i64() == Some(id));
    let i = found.next().ok_or(StatusActivationError::Invalid)?.0;
    if found.next().is_some() {
        return Err(StatusActivationError::Invalid);
    }
    Ok(i)
}
impl StatusBattle {
    pub fn new() -> Self {
        Self {
            effects: HashMap::new(),
            next_id: 1,
        }
    }
    /// Executes one status-only activation atomically. Timer events include the
    /// owner ID so the engine can distinguish per-entity timer IDs.
    pub fn activate(
        &mut self,
        entities: &mut Vec<Value>,
        target_id: i64,
        attacker_id: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, StatusActivationError> {
        if defs.iter().any(|d| {
            d["type"] != json!(1)
                || crate::combat_truth::truth(&d["extra"]["useActivateIds"])
                || crate::combat_truth::truth(&d["extra"]["clearActivateIds"])
        }) {
            return Err(StatusActivationError::Unsupported);
        }
        let mut seen = HashSet::new();
        for entity in entities.iter() {
            let id = entity["entityId"]
                .as_i64()
                .ok_or(StatusActivationError::Invalid)?;
            if !seen.insert(id) {
                return Err(StatusActivationError::Invalid);
            }
        }
        let ti = index(entities, target_id)?;
        let ai = index(entities, attacker_id)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut seq = ActivationSequence::new(
            copy[ti].clone(),
            copy[ai].clone(),
            defs,
            skill,
            level,
            state.next_id,
        )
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
                let owner = cmd[2].as_i64().ok_or(StatusActivationError::Invalid)?;
                let i = index(&copy, owner)?;
                let mut actions = Vec::new();
                state
                    .effects
                    .entry(owner)
                    .or_default()
                    .apply_assigned(&mut copy[i], &cmd[4], id, &mut actions)
                    .map_err(|_| StatusActivationError::Status)?;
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
        *entities = copy;
        Ok(
            json!({"recipient":result["recipient"],"buffInfos":result["buffInfos"],"events":events,"rollsUsed":n}),
        )
    }
    /// Expire the assigned buff on its owner, preserving state if validation fails.
    pub fn expire(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        buff_id: u64,
    ) -> Result<Vec<Value>, StatusActivationError> {
        let i = index(entities, owner)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let effects = state
            .effects
            .get_mut(&owner)
            .ok_or(StatusActivationError::Invalid)?;
        let mut events = Vec::new();
        effects
            .expire(&mut copy[i], buff_id, &mut events)
            .map_err(|_| StatusActivationError::Status)?;
        *self = state;
        *entities = copy;
        Ok(events)
    }
    pub fn snapshot(&self, owner: i64) -> Option<Value> {
        self.effects.get(&owner).map(StatusEffects::snapshot)
    }
    /// Execute removeBuff against the owner's current status effects. Each
    /// query sees the results of all previous clear operations.
    pub fn remove_statuses(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        data: &Value,
    ) -> Result<Vec<Value>, StatusActivationError> {
        let i = index(entities, owner)?;
        let mut queries = crate::combat_remove_effect::RemovalSequence::new(data)
            .map_err(|_| StatusActivationError::Unsupported)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut events = Vec::new();
        if let Some(effects) = state.effects.get_mut(&owner) {
            while let Some(query) = queries.next_query() {
                let field = query[0].as_str().ok_or(StatusActivationError::Invalid)?;
                let ids = effects
                    .find_by(field, &query[1])
                    .map_err(|_| StatusActivationError::Status)?;
                for id in ids {
                    effects
                        .clear(&mut copy[i], id, &mut events)
                        .map_err(|_| StatusActivationError::Status)?;
                }
            }
        }
        *self = state;
        *entities = copy;
        Ok(events)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status(id: i64, name: &str, attacker: i64, hit: f64) -> Value {
        json!({"type":1,"kindId":id,"effect":name,"effectId":0,"wordId":0,"isAttacker":attacker,"hitRate":hit,"timeout":2,"overlapTimes":1,"extra":{"status":name}})
    }
    #[test]
    fn different_entities_keep_independent_statuses_and_global_ids() {
        let mut b = StatusBattle::new();
        let mut c = vec![
            json!({"entityId":1}),
            json!({"entityId":2}),
            json!({"entityId":3}),
        ];
        b.activate(
            &mut c,
            1,
            2,
            vec![
                status(1, "dizziness", 0, 0.0),
                status(2, "invincible", 1, 0.0),
            ],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        b.activate(
            &mut c,
            3,
            1,
            vec![status(3, "silence", 0, 0.0)],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        assert_eq!(c[0]["dizziness"], true);
        assert_eq!(c[1]["invincible"], true);
        assert_eq!(c[2]["silence"], true);
        assert_eq!(b.next_id, 4);
        b.expire(&mut c, 2, 2).unwrap();
        assert_eq!(c[1]["invincible"], false);
        assert_eq!(c[0]["dizziness"], true);
    }
    #[test]
    fn same_attacker_and_target_share_one_effect_store() {
        let mut b = StatusBattle::new();
        let mut c = vec![json!({"entityId":1})];
        b.activate(
            &mut c,
            1,
            1,
            vec![status(1, "dizziness", 1, 0.0)],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        assert_eq!(c[0]["dizziness"], true);
        assert_eq!(b.snapshot(1).unwrap().as_array().unwrap().len(), 1);
    }
    #[test]
    fn rejects_invalid_work_without_partial_changes() {
        let mut b = StatusBattle::new();
        let mut c = vec![json!({"entityId":1}), json!({"entityId":2})];
        let before = c.clone();
        let defs = vec![status(1, "dizziness", 0, 0.0), status(2, "repeled", 0, 0.0)];
        assert!(b
            .activate(&mut c, 1, 2, defs, json!({}), json!(1), &[])
            .is_err());
        assert_eq!(c, before);
        assert_eq!(b.next_id, 1);
        assert!(b.snapshot(1).is_none());
    }
    #[test]
    fn removal_uses_group_order_and_rechecks_after_each_query() {
        let mut b = StatusBattle::new();
        let mut c = vec![json!({"entityId":1}), json!({"entityId":2})];
        let mut first = status(7, "dizziness", 0, 0.0);
        first["effectType"] = json!(2);
        let mut second = status(8, "invincible", 0, 0.0);
        second["effectType"] = json!(2);
        let mut third = status(9, "dizziness", 0, 0.0);
        third["effectType"] = json!(2);
        b.activate(
            &mut c,
            1,
            2,
            vec![first, second, third],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        let data = json!({"effect":"removeBuff","extra":{"buffIds":["7",7],"effectType":2}});
        let events = b.remove_statuses(&mut c, 1, &data).unwrap();
        assert_eq!(
            events,
            vec![
                json!(["clearTimeout", 1]),
                json!(["clearTimeout", 3]),
                json!(["clearTimeout", 2])
            ]
        );
        assert_eq!(c[0]["dizziness"], false);
        assert_eq!(c[0]["invincible"], false);
        assert_eq!(b.snapshot(1).unwrap().as_array().unwrap().len(), 0);
    }
}
