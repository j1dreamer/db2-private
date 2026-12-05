//! Dynamic effect scheduling; the caller owns the deterministic battle scheduler.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum ScheduleError {
    Invalid,
}
#[derive(Clone)]
pub struct DynamicSchedule {
    pub attacker_id: Value,
    pub interval_ms: f64,
    pub times: u64,
    limit: u64,
    pub phase: u8,
    pub delay_ms: f64,
}
impl DynamicSchedule {
    pub fn new(data: &Value, attacker: &Value) -> Result<Self, ScheduleError> {
        let timeout = data["timeout"]
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or(ScheduleError::Invalid)?;
        let delay = data["extra"]["delay"].as_f64().unwrap_or(0.0) * 1000.0;
        let limit = data["extra"]["times"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or(ScheduleError::Invalid)?;
        let interval = ((1000.0 * timeout - delay) / limit as f64).max(0.0);
        if !delay.is_finite() || delay < 0.0 || !interval.is_finite() {
            return Err(ScheduleError::Invalid);
        }
        Ok(Self {
            attacker_id: attacker["entityId"].clone(),
            interval_ms: interval,
            times: 0,
            limit,
            phase: 1,
            delay_ms: delay,
        })
    }
    /// Timeout fired; returns the interval to register. Duplicate/late timers are ignored.
    pub fn timeout(&mut self) -> Option<f64> {
        if self.phase != 1 {
            return None;
        }
        self.phase = 2;
        Some(self.interval_ms)
    }
    /// Returns whether the effect callback should run on this interval.
    pub fn tick(&mut self) -> bool {
        if self.phase != 2 || self.times == self.limit {
            return false;
        }
        self.times += 1;
        true
    }
    /// Remove the schedule and clear the original skill's per-target tracking.
    pub fn remove(&mut self, data: &Value, attacker: &mut Value) -> Result<(), ScheduleError> {
        if data["dynamicType"] == json!(2) {
            let key = match &data["skillData"]["kindId"] {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(ScheduleError::Invalid),
            };
            if let Some(obj) = attacker["fightSkills"][&key].as_object_mut() {
                obj.shift_remove("usedTargetIds");
            }
        }
        self.phase = 0;
        Ok(())
    }
}
