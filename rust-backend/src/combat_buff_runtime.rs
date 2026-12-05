//! Restricted scheduler integration for status and numeric buffs. It is not a
//! full battle replay and rejects callbacks that need other combat subsystems.
use crate::{
    combat_buff_battle::BuffBattle,
    combat_scheduler::{CombatScheduler, SchedulerError},
};
use serde_json::{json, Value};
use std::collections::HashMap;
#[derive(Debug)]
pub enum BuffRuntimeError {
    Invalid,
    Battle,
    Timer,
}
#[derive(Clone, Default)]
pub struct BuffRuntime {
    pub battle: BuffBattle,
    scheduler: CombatScheduler,
    local: HashMap<(i64, i64, u64), u64>,
    callbacks: HashMap<u64, (i64, i64, u64, u64)>,
}
impl BuffRuntime {
    pub fn new() -> Self {
        Self::default()
    }
    fn consume(&mut self, events: &Value) -> Result<(), BuffRuntimeError> {
        for e in events.as_array().ok_or(BuffRuntimeError::Invalid)? {
            let owner = e[0].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let kind = e[1].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let buff = e[2].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            let action = &e[3];
            let local = action[1].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            let key = (owner, kind, local);
            match action[0].as_str() {
                Some("setTimeout") => {
                    let ms = action[2].as_f64().ok_or(BuffRuntimeError::Invalid)?;
                    if self.local.contains_key(&key) {
                        return Err(BuffRuntimeError::Invalid);
                    }
                    let id = self
                        .scheduler
                        .schedule(ms / 1000.0, false)
                        .map_err(|_| BuffRuntimeError::Timer)?;
                    self.local.insert(key, id);
                    self.callbacks.insert(id, (owner, kind, local, buff));
                }
                Some("clearTimeout") => {
                    if let Some(id) = self.local.remove(&key) {
                        self.scheduler.cancel(id);
                        self.callbacks.remove(&id);
                    }
                }
                _ => return Err(BuffRuntimeError::Invalid),
            }
        }
        Ok(())
    }
    pub fn activate(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffRuntimeError> {
        let mut state = self.clone();
        let mut copy = entities.clone();
        let result = state
            .battle
            .activate(&mut copy, target, attacker, defs, skill, level, rolls)
            .map_err(|_| BuffRuntimeError::Battle)?;
        state.consume(&result["events"])?;
        *self = state;
        *entities = copy;
        Ok(result)
    }
    /// One scheduler update in seconds. Expirations run in registration order.
    pub fn advance(
        &mut self,
        entities: &mut Vec<Value>,
        dt: f64,
    ) -> Result<Vec<Value>, BuffRuntimeError> {
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut fired = Vec::new();
        let battle = &mut state.battle;
        let local = &mut state.local;
        let callbacks = &mut state.callbacks;
        state
            .scheduler
            .update(dt, |_, id| {
                let (owner, kind, local_id, buff_id) =
                    callbacks.remove(&id).ok_or(SchedulerError::Invalid)?;
                local.remove(&(owner, kind, local_id));
                battle
                    .expire(&mut copy, owner, kind, buff_id)
                    .map_err(|_| SchedulerError::Invalid)?;
                fired.push(json!([owner, kind, buff_id]));
                Ok(())
            })
            .map_err(|_| BuffRuntimeError::Timer)?;
        *self = state;
        *entities = copy;
        Ok(fired)
    }
    pub fn timer_count(&self) -> usize {
        self.local.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn buff(timeout: i64, overlap: i64) -> Value {
        json!({"type":2,"kindId":1,"effect":"attackBuff","timeout":timeout,"overlapTimes":overlap,"extra":{"symbol":"+","growth":0,"atk":10}})
    }
    #[test]
    fn timers_apply_then_expire_in_scheduler_ticks() {
        let mut b = BuffRuntime::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        b.activate(&mut c, 1, 2, vec![buff(1, 2)], json!({}), json!(1), &[])
            .unwrap();
        assert_eq!(c[0]["atk"], 110.0);
        assert_eq!(b.timer_count(), 1);
        assert!(b.advance(&mut c, 0.5).unwrap().is_empty());
        assert!(b.advance(&mut c, 0.5).unwrap().is_empty());
        assert_eq!(b.advance(&mut c, 0.5).unwrap(), vec![json!([1, 2, 1])]);
        assert_eq!(c[0]["atk"], 100.0);
        assert_eq!(b.timer_count(), 0);
    }
    #[test]
    fn replacing_overlapping_buff_cancels_old_timer() {
        let mut b = BuffRuntime::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        b.activate(
            &mut c,
            1,
            2,
            vec![buff(1, 0), buff(2, 0)],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        assert_eq!(c[0]["atk"], 110.0);
        assert_eq!(b.timer_count(), 1);
        b.advance(&mut c, 0.1).unwrap();
        assert!(b.advance(&mut c, 1.0).unwrap().is_empty());
        assert_eq!(b.advance(&mut c, 1.0).unwrap(), vec![json!([1, 2, 2])]);
        assert_eq!(c[0]["atk"], 100.0);
    }
}
