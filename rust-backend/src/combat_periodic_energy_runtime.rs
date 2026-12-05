//! Limited one-effect runtime for periodic MP. The complete battle engine still
//! owns effect overlap, target resolution, other callbacks, and replay ordering.
use crate::{combat_periodic_energy::PeriodicEnergy, combat_timer::ScheduledTimer};
use serde_json::Value;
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
struct Timer {
    kind: Kind,
    clock: ScheduledTimer,
}
#[derive(Clone)]
pub struct PeriodicEnergyRuntime {
    effect: PeriodicEnergy,
    timers: Vec<Timer>,
}
impl PeriodicEnergyRuntime {
    pub fn new(data: Value, target: Value, attacker: &Value) -> Result<Self, RuntimeError> {
        let timeout = data["timeout"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or(RuntimeError::Invalid)?;
        let effect =
            PeriodicEnergy::new(data, target, attacker).map_err(|_| RuntimeError::Effect)?;
        let delay = effect.schedule.delay_ms / 1000.0;
        let mut timers = vec![Timer {
            kind: Kind::Delay,
            clock: ScheduledTimer::new(delay, Some(0), 0.0).map_err(|_| RuntimeError::Timer)?,
        }];
        if timeout > 0.0 {
            timers.push(Timer {
                kind: Kind::Expire,
                clock: ScheduledTimer::new(timeout + 0.5, Some(0), 0.0)
                    .map_err(|_| RuntimeError::Timer)?,
            });
        }
        Ok(Self { effect, timers })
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
        let limit = state.timers.len();
        let mut i = 0;
        while i < limit && i < state.timers.len() {
            let fired = state.timers[i]
                .clock
                .update(dt)
                .map_err(|_| RuntimeError::Timer)?
                .is_some();
            if !fired {
                i += 1;
                continue;
            }
            match state.timers[i].kind {
                Kind::Delay => {
                    let interval = state
                        .effect
                        .activate_interval()
                        .ok_or(RuntimeError::Effect)?
                        / 1000.0;
                    state.timers.push(Timer {
                        kind: Kind::Interval,
                        clock: ScheduledTimer::new(interval, None, 0.0)
                            .map_err(|_| RuntimeError::Timer)?,
                    });
                    state.timers.remove(i);
                }
                Kind::Expire => {
                    state.effect.schedule.phase = 0;
                    state.timers.remove(i);
                    state
                        .timers
                        .retain(|t| t.kind != Kind::Interval && t.kind != Kind::Delay);
                }
                Kind::Interval => {
                    events.extend(
                        state
                            .effect
                            .tick(&mut copy, auto)
                            .map_err(|_| RuntimeError::Effect)?,
                    );
                    i += 1;
                }
            }
        }
        *self = state;
        *entities = copy;
        Ok(events)
    }
}
