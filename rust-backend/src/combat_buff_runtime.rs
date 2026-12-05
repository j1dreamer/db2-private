//! Restricted scheduler integration for status and numeric buffs. It is not a
//! full battle replay and rejects callbacks that need other combat subsystems.
use crate::{combat_buff_battle::BuffBattle, combat_timer::ScheduledTimer};
use serde_json::{json, Value};
#[derive(Debug)]
pub enum BuffRuntimeError {
    Invalid,
    Battle,
    Timer,
}
#[derive(Clone)]
struct Timer {
    owner: i64,
    kind: i64,
    local: u64,
    buff_id: u64,
    clock: ScheduledTimer,
}
#[derive(Clone, Default)]
pub struct BuffRuntime {
    pub battle: BuffBattle,
    timers: Vec<Timer>,
}
impl BuffRuntime {
    pub fn new() -> Self {
        Self {
            battle: BuffBattle::new(),
            timers: Vec::new(),
        }
    }
    fn consume(&mut self, events: &Value) -> Result<(), BuffRuntimeError> {
        for e in events.as_array().ok_or(BuffRuntimeError::Invalid)? {
            let owner = e[0].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let kind = e[1].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let buff = e[2].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            let action = &e[3];
            let local = action[1].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            match action[0].as_str() {
                Some("setTimeout") => {
                    let ms = action[2].as_f64().ok_or(BuffRuntimeError::Invalid)?;
                    if self
                        .timers
                        .iter()
                        .any(|t| t.owner == owner && t.kind == kind && t.local == local)
                    {
                        return Err(BuffRuntimeError::Invalid);
                    }
                    let clock = ScheduledTimer::new(ms / 1000.0, Some(0), 0.0)
                        .map_err(|_| BuffRuntimeError::Timer)?;
                    self.timers.push(Timer {
                        owner,
                        kind,
                        local,
                        buff_id: buff,
                        clock,
                    });
                }
                Some("clearTimeout") => self
                    .timers
                    .retain(|t| !(t.owner == owner && t.kind == kind && t.local == local)),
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
        for timer in &mut state.timers {
            if timer
                .clock
                .update(dt)
                .map_err(|_| BuffRuntimeError::Timer)?
                .is_some()
            {
                state
                    .battle
                    .expire(&mut copy, timer.owner, timer.kind, timer.buff_id)
                    .map_err(|_| BuffRuntimeError::Battle)?;
                fired.push(json!([timer.owner, timer.kind, timer.buff_id]));
            }
        }
        state.timers.retain(|t| t.clock.running);
        *self = state;
        *entities = copy;
        Ok(fired)
    }
    pub fn timer_count(&self) -> usize {
        self.timers.len()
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
