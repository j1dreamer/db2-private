//! Battle scheduler for independent timeout/interval targets. Callbacks may add
//! or cancel timers during an update, as in the original game scheduler.
use crate::combat_timer::ScheduledTimer;
#[derive(Debug)]
pub enum SchedulerError {
    Invalid,
    Timer,
}
#[derive(Clone)]
struct Entry {
    id: u64,
    clock: ScheduledTimer,
}
#[derive(Clone)]
pub struct CombatScheduler {
    timers: Vec<Entry>,
    next_id: u64,
    current: Option<u64>,
    cancel_current: bool,
    updating: bool,
}
impl Default for CombatScheduler {
    fn default() -> Self {
        Self::new()
    }
}
impl CombatScheduler {
    pub fn new() -> Self {
        Self {
            timers: Vec::new(),
            next_id: 1,
            current: None,
            cancel_current: false,
            updating: false,
        }
    }
    /// interval is in seconds; `repeat` creates an interval instead of a timeout.
    pub fn schedule(&mut self, interval: f64, repeat: bool) -> Result<u64, SchedulerError> {
        let clock = ScheduledTimer::new(interval, if repeat { None } else { Some(0) }, 0.0)
            .map_err(|_| SchedulerError::Timer)?;
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or(SchedulerError::Invalid)?;
        self.timers.push(Entry { id, clock });
        Ok(id)
    }
    pub fn cancel(&mut self, id: u64) {
        if self.current == Some(id) {
            self.cancel_current = true
        } else {
            self.timers.retain(|t| t.id != id)
        }
    }
    pub fn active_ids(&self) -> Vec<u64> {
        self.timers.iter().map(|t| t.id).collect()
    }
    /// Invoke callbacks in game order. Nested update calls are rejected; caller is
    /// responsible for handling callback failures transactionally at battle level.
    pub fn update<F>(&mut self, dt: f64, mut callback: F) -> Result<(), SchedulerError>
    where
        F: FnMut(&mut Self, u64) -> Result<(), SchedulerError>,
    {
        if self.updating || !dt.is_finite() || dt < 0.0 {
            return Err(SchedulerError::Invalid);
        }
        self.updating = true;
        let result = (|| {
            let limit = self.timers.len();
            let mut i = 0;
            while i < limit && i < self.timers.len() {
                let id = self.timers[i].id;
                let fired = self.timers[i]
                    .clock
                    .update(dt)
                    .map_err(|_| SchedulerError::Timer)?
                    .is_some();
                if !fired {
                    i += 1;
                    continue;
                }
                self.current = Some(id);
                self.cancel_current = false;
                callback(self, id)?;
                let should_remove = self.cancel_current
                    || self
                        .timers
                        .iter()
                        .find(|t| t.id == id)
                        .is_some_and(|t| !t.clock.running);
                if should_remove {
                    self.timers.retain(|t| t.id != id)
                } else {
                    i += 1
                }
                self.current = None;
                self.cancel_current = false;
            }
            Ok(())
        })();
        self.current = None;
        self.cancel_current = false;
        self.updating = false;
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_can_add_and_cancel_timers() {
        let mut s = CombatScheduler::new();
        let a = s.schedule(0.0, false).unwrap();
        let b = s.schedule(0.0, false).unwrap();
        let mut events = Vec::new();
        s.update(0.1, |_, _| Ok(())).unwrap();
        s.update(0.1, |s, id| {
            events.push(id);
            if id == a {
                s.cancel(b);
                s.schedule(0.0, false)?;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(events, vec![a]);
        assert_eq!(s.active_ids(), vec![3]);
        s.update(0.1, |_, id| {
            events.push(id);
            Ok(())
        })
        .unwrap();
        s.update(0.1, |_, id| {
            events.push(id);
            Ok(())
        })
        .unwrap();
        assert_eq!(events, vec![1, 3]);
    }
}
