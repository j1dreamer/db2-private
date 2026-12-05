//! Limited one-effect runtime for periodic MP using the shared battle scheduler.
//! Full replay still owns overlap, target resolution and other callbacks.
use crate::{
    combat_periodic_energy::PeriodicEnergy,
    combat_scheduler::{CombatScheduler, SchedulerError},
};
use serde_json::Value;
use std::collections::HashMap;
#[derive(Debug)]
pub enum RuntimeError {
    Invalid,
    Timer,
    Effect,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Delay,
    Expire,
    Interval,
}
#[derive(Clone)]
pub struct PeriodicEnergyRuntime {
    effect: PeriodicEnergy,
    scheduler: CombatScheduler,
    kinds: HashMap<u64, Kind>,
}
impl PeriodicEnergyRuntime {
    pub fn new(data: Value, target: Value, attacker: &Value) -> Result<Self, RuntimeError> {
        let timeout = data["timeout"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or(RuntimeError::Invalid)?;
        let effect =
            PeriodicEnergy::new(data, target, attacker).map_err(|_| RuntimeError::Effect)?;
        let mut scheduler = CombatScheduler::new();
        let mut kinds = HashMap::new();
        let delay = scheduler
            .schedule(effect.schedule.delay_ms / 1000.0, false)
            .map_err(|_| RuntimeError::Timer)?;
        kinds.insert(delay, Kind::Delay);
        if timeout > 0.0 {
            let expiry = scheduler
                .schedule(timeout + 0.5, false)
                .map_err(|_| RuntimeError::Timer)?;
            kinds.insert(expiry, Kind::Expire);
        }
        Ok(Self {
            effect,
            scheduler,
            kinds,
        })
    }
    /// Advance in seconds, retaining original scheduler insertion/removal order.
    pub fn advance(
        &mut self,
        entities: &mut Vec<Value>,
        dt: f64,
        auto: bool,
    ) -> Result<Vec<Value>, RuntimeError> {
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut events = Vec::new();
        let effect = &mut state.effect;
        let kinds = &mut state.kinds;
        state
            .scheduler
            .update(dt, |scheduler, id| {
                match *kinds.get(&id).ok_or(SchedulerError::Invalid)? {
                    Kind::Delay => {
                        kinds.remove(&id);
                        let interval =
                            effect.activate_interval().ok_or(SchedulerError::Invalid)? / 1000.0;
                        let timer = scheduler.schedule(interval, true)?;
                        kinds.insert(timer, Kind::Interval);
                    }
                    Kind::Expire => {
                        kinds.remove(&id);
                        effect.schedule.phase = 0;
                        let cancel: Vec<u64> = kinds
                            .iter()
                            .filter_map(|(id, kind)| {
                                if *kind == Kind::Interval || *kind == Kind::Delay {
                                    Some(*id)
                                } else {
                                    None
                                }
                            })
                            .collect();
                        for id in cancel {
                            scheduler.cancel(id);
                            kinds.remove(&id);
                        }
                    }
                    Kind::Interval => events.extend(
                        effect
                            .tick(&mut copy, auto)
                            .map_err(|_| SchedulerError::Invalid)?,
                    ),
                }
                Ok(())
            })
            .map_err(|_| RuntimeError::Timer)?;
        *self = state;
        *entities = copy;
        Ok(events)
    }
}
