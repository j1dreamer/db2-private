//! Deterministic battle tick orchestration. Entity and skill execution are supplied
//! by the future Rust combat engine; no wall-clock timers run in this module.
use serde_json::{json, Map, Value};
#[derive(Debug)]
pub enum TimerError {
    Invalid,
}
pub struct BattleTimer {
    pub delay: f64,
    pub tick_number: u64,
    pub total_dt: f64,
    pub running: bool,
}
impl BattleTimer {
    pub fn new(delay: f64) -> Result<Self, TimerError> {
        let delay = if delay == 0.0 { 0.1 } else { delay };
        if !delay.is_finite() || delay <= 0.0 {
            return Err(TimerError::Invalid);
        }
        Ok(Self {
            delay,
            tick_number: 0,
            total_dt: 0.0,
            running: true,
        })
    }
    /// Process one elapsed-time event. `close_at` represents the area closing during
    /// its timeTick callback; the remainder of that tick still executes like JS.
    pub fn tick(
        &mut self,
        millis: f64,
        debug_delay: bool,
        instant: bool,
        battle: &str,
        manual: &mut Map<String, Value>,
        pending: &mut Vec<Value>,
        close_at: Option<u64>,
        events: &mut Vec<Value>,
    ) -> Result<(), TimerError> {
        if !millis.is_finite() || millis < 0.0 {
            return Err(TimerError::Invalid);
        }
        self.total_dt += millis / 1000.0;
        let steps = (self.total_dt / self.delay).floor();
        if !steps.is_finite() || steps > 1_000_000.0 {
            return Err(TimerError::Invalid);
        }
        let steps = steps as u64;
        let start = if debug_delay { 0.0 } else { 2.5 };
        let recordable = ["SMAP", "TAIL", "BOSS", "GUILD_BOSS"].contains(&battle);
        for _ in 0..steps {
            if !self.running {
                return Ok(());
            }
            self.tick_number = self.tick_number.checked_add(1).ok_or(TimerError::Invalid)?;
            let active = self.delay * self.tick_number as f64 > start;
            events.push(json!(["action", self.tick_number]));
            if active {
                events.push(json!(["skill", self.tick_number]));
            }
            events.push(json!(["scheduler", self.tick_number]));
            if active {
                events.push(json!(["ai", self.tick_number]));
            }
            events.push(json!(["time", self.tick_number]));
            if close_at == Some(self.tick_number) {
                self.running = false;
            }
            let key = self.tick_number.to_string();
            if recordable && instant {
                if let Some(list) = manual.get(&key).and_then(Value::as_array) {
                    for item in list {
                        events.push(json!([
                            "use",
                            self.tick_number,
                            item["teamId"],
                            item["skillId"]
                        ]));
                    }
                }
            }
            if recordable && !instant && !pending.is_empty() {
                let entry = manual
                    .entry(key)
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .ok_or(TimerError::Invalid)?;
                entry.extend(pending.iter().cloned());
            }
            for item in pending.drain(..) {
                events.push(json!([
                    "use",
                    self.tick_number,
                    item["teamId"],
                    item["skillId"]
                ]));
            }
        }
        self.total_dt -= steps as f64 * self.delay;
        Ok(())
    }
}

/// Original scheduler callback timing, independent of the scheduler's target map.
#[derive(Clone)]
pub struct ScheduledTimer {
    pub interval: f64,
    pub delay: f64,
    pub elapsed: f64,
    pub executed: u64,
    pub repeat: u64,
    pub running: bool,
    use_delay: bool,
}
impl ScheduledTimer {
    pub const REPEAT_FOREVER: u64 = 4294967294;
    pub fn new(interval: f64, repeat: Option<u64>, delay: f64) -> Result<Self, TimerError> {
        if !interval.is_finite() || !delay.is_finite() || interval < 0.0 || delay < 0.0 {
            return Err(TimerError::Invalid);
        }
        Ok(Self {
            interval,
            delay,
            elapsed: -1.0,
            executed: 0,
            repeat: repeat.unwrap_or(Self::REPEAT_FOREVER),
            running: true,
            use_delay: delay > 0.0,
        })
    }
    /// Returns the elapsed value passed to the callback, if one fires.
    pub fn update(&mut self, dt: f64) -> Result<Option<f64>, TimerError> {
        if !self.running {
            return Ok(None);
        }
        if !dt.is_finite() || dt < 0.0 {
            return Err(TimerError::Invalid);
        }
        if self.elapsed == -1.0 {
            self.elapsed = 0.0;
            self.executed = 0;
            return Ok(None);
        }
        self.elapsed += dt;
        let mut fired = None;
        if self.repeat == Self::REPEAT_FOREVER && !self.use_delay {
            if self.elapsed >= self.interval {
                fired = Some(self.elapsed);
                self.elapsed = 0.0
            }
        } else {
            if self.use_delay {
                if self.elapsed >= self.delay {
                    fired = Some(self.elapsed);
                    self.elapsed -= self.delay;
                    self.executed += 1;
                    self.use_delay = false;
                }
            } else if self.elapsed >= self.interval {
                fired = Some(self.elapsed);
                self.elapsed = 0.0;
                self.executed += 1;
            }
            if self.executed > self.repeat {
                self.running = false;
            }
        }
        Ok(fired)
    }
}
