//! Lifetimes and overlap handling for numeric static buffs. Scheduler and
//! nested activations are supplied by the battle engine.
use crate::{combat_static::StaticEffect, combat_static_energy::EnergyEffect};
use serde_json::{json, Value};
#[derive(Debug)]
pub enum LifecycleError {
    Invalid,
    Unsupported,
    Effect,
}
#[derive(Clone)]
enum Effect {
    Numeric(StaticEffect),
    Energy(EnergyEffect),
}
#[derive(Clone)]
struct Entry {
    id: u64,
    data: Value,
    effect: Effect,
    timer: Option<u64>,
    active: bool,
}
#[derive(Clone)]
pub struct StaticEffects {
    entries: Vec<Entry>,
    effect_order: Vec<String>,
    next_timer: u64,
}
impl Default for StaticEffects {
    fn default() -> Self {
        Self::new()
    }
}
impl StaticEffects {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            effect_order: Vec::new(),
            next_timer: 1,
        }
    }
    /// IDs are allocated by the battle-wide buff sequence. Events must be
    /// dispatched to the scheduler in order, scoped by character ID.
    pub fn apply(
        &mut self,
        character: &mut Value,
        attacker: &Value,
        data: &Value,
        id: u64,
    ) -> Result<Vec<Value>, LifecycleError> {
        if id == 0 || self.entries.iter().any(|e| e.id == id) {
            return Err(LifecycleError::Invalid);
        }
        if crate::combat_truth::truth(&data["extra"]["useActivateIds"])
            || crate::combat_truth::truth(&data["extra"]["clearActivateIds"])
        {
            return Err(LifecycleError::Unsupported);
        }
        let name = data["effect"].as_str().ok_or(LifecycleError::Invalid)?;
        let overlap = data["overlapTimes"]
            .as_u64()
            .ok_or(LifecycleError::Invalid)? as usize;
        let timeout = data["timeout"]
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or(LifecycleError::Invalid)?;
        let mut state = self.clone();
        let mut c = character.clone();
        let mut events = Vec::new();
        let old: Vec<u64> = state
            .entries
            .iter()
            .filter(|e| e.active && e.data["effect"] == name)
            .map(|e| e.id)
            .collect();
        if old.len() > overlap {
            state.clear_inner(&mut c, old[0], &mut events)?;
        }
        if !state.effect_order.iter().any(|value| value == name) {
            state.effect_order.push(name.to_owned());
        }
        let is_energy = crate::combat_truth::truth(&data["extra"]["mp"])
            || crate::combat_truth::truth(&data["extra"]["maxMpRate"]);
        let (effect, stored) = if is_energy {
            // The shipped static MP effect reduces energy; positive/complex
            // effects need automatic skill callbacks from the full engine.
            let rate = data["extra"]["maxMpRate"]
                .as_f64()
                .ok_or(LifecycleError::Unsupported)?;
            let growth = data["extra"]["growth"].as_f64().unwrap_or(0.0)
                * data["skillLevel"].as_f64().ok_or(LifecycleError::Invalid)?;
            if data["extra"]["symbol"] != "+"
                || crate::combat_truth::truth(&data["extra"]["mp"])
                || rate + growth > 0.0
            {
                return Err(LifecycleError::Unsupported);
            }
            let energy = EnergyEffect::apply(&mut c, data, false, &mut events)
                .map_err(|_| LifecycleError::Effect)?;
            (Effect::Energy(energy), data.clone())
        } else {
            let numeric = StaticEffect::apply(&mut c, attacker, data, id, &mut events)
                .map_err(|_| LifecycleError::Effect)?;
            let stored = numeric.data.clone();
            (Effect::Numeric(numeric), stored)
        };
        let timer = if timeout > 0.0 {
            let t = state.next_timer;
            state.next_timer = t.checked_add(1).ok_or(LifecycleError::Invalid)?;
            events.push(json!(["setTimeout", t, timeout * 1000.0]));
            Some(t)
        } else {
            None
        };
        state.entries.push(Entry {
            id,
            data: stored,
            effect,
            timer,
            active: true,
        });
        *self = state;
        *character = c;
        Ok(events)
    }
    fn clear_inner(
        &mut self,
        c: &mut Value,
        id: u64,
        events: &mut Vec<Value>,
    ) -> Result<(), LifecycleError> {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id && e.active) {
            if let Some(t) = e.timer.take() {
                events.push(json!(["clearTimeout", t]));
                match &e.effect {
                    Effect::Numeric(effect) => effect
                        .remove(c, events)
                        .map_err(|_| LifecycleError::Effect)?,
                    Effect::Energy(effect) => {
                        effect.remove(c).map_err(|_| LifecycleError::Effect)?
                    }
                }
                e.active = false;
            }
        }
        self.effect_order.retain(|name| {
            self.entries
                .iter()
                .any(|entry| entry.active && entry.data["effect"] == *name)
        });
        Ok(())
    }
    pub fn clear(&mut self, c: &mut Value, id: u64) -> Result<Vec<Value>, LifecycleError> {
        let mut s = self.clone();
        let mut copy = c.clone();
        let mut ev = Vec::new();
        s.clear_inner(&mut copy, id, &mut ev)?;
        *self = s;
        *c = copy;
        Ok(ev)
    }
    pub fn expire(&mut self, c: &mut Value, id: u64) -> Result<Vec<Value>, LifecycleError> {
        let mut s = self.clone();
        let mut copy = c.clone();
        let mut ev = Vec::new();
        if let Some(e) = s.entries.iter_mut().find(|e| e.id == id && e.active) {
            if e.timer.take().is_some() {
                match &e.effect {
                    Effect::Numeric(effect) => effect
                        .remove(&mut copy, &mut ev)
                        .map_err(|_| LifecycleError::Effect)?,
                    Effect::Energy(effect) => effect
                        .remove(&mut copy)
                        .map_err(|_| LifecycleError::Effect)?,
                }
                e.active = false;
            }
        }
        s.effect_order.retain(|name| {
            s.entries
                .iter()
                .any(|entry| entry.active && entry.data["effect"] == *name)
        });
        *self = s;
        *c = copy;
        Ok(ev)
    }
    pub fn snapshot(&self) -> Value {
        json!(self.entries.iter().filter(|e|e.active).map(|e|json!({"id":e.id,"effect":e.data["effect"],"interval":e.timer,"timeout":e.data["timeout"]})).collect::<Vec<_>>())
    }
    pub fn find_by(&self, field: &str, value: &Value) -> Result<Vec<u64>, LifecycleError> {
        if field != "kindId" && field != "effectType" {
            return Err(LifecycleError::Unsupported);
        }
        let mut ids = Vec::new();
        for effect in &self.effect_order {
            for entry in self
                .entries
                .iter()
                .filter(|e| e.active && e.data["effect"] == *effect)
            {
                if crate::combat_truth::loose_equal(&entry.data[field], value) {
                    ids.push(entry.id);
                }
            }
        }
        Ok(ids)
    }
}
