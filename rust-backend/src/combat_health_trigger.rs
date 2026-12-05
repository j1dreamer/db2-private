//! Health threshold special buffs. The caller executes clear/activation commands.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum TriggerError {
    Invalid,
    Unsupported,
}
pub struct HealthTrigger {
    data: Value,
    pub cost_hp: f64,
    pub threshold: f64,
    pub installed: bool,
}
impl HealthTrigger {
    pub fn new(data: Value, max_hp: f64) -> Result<Self, TriggerError> {
        let effect = data["effect"].as_str().ok_or(TriggerError::Invalid)?;
        let threshold = if effect == "reduceHpTrigger" {
            max_hp
                * data["extra"]["hpPct"]
                    .as_f64()
                    .ok_or(TriggerError::Invalid)?
        } else if effect == "hpPctTrigger" {
            0.0
        } else {
            return Err(TriggerError::Unsupported);
        };
        if !max_hp.is_finite() || !threshold.is_finite() {
            return Err(TriggerError::Invalid);
        }
        let installed =
            effect == "reduceHpTrigger" || !crate::combat_truth::truth(&data["extra"]["isInstant"]);
        Ok(Self {
            data,
            cost_hp: 0.0,
            threshold,
            installed,
        })
    }
    /// Initial HP percent is checked even when the handler is not installed.
    pub fn initial(&mut self, hp_pct: f64, roll: Option<f64>) -> Result<Vec<Value>, TriggerError> {
        if self.data["effect"] == "hpPctTrigger" {
            self.evaluate(0.0, hp_pct, roll)
        } else {
            Ok(Vec::new())
        }
    }
    /// Events received by the registered HP change handler. Negative delta is damage.
    pub fn changed(
        &mut self,
        delta: f64,
        hp_pct: f64,
        roll: Option<f64>,
    ) -> Result<Vec<Value>, TriggerError> {
        if !self.installed {
            return Ok(Vec::new());
        }
        self.evaluate(delta, hp_pct, roll)
    }
    fn evaluate(
        &mut self,
        delta: f64,
        hp_pct: f64,
        roll: Option<f64>,
    ) -> Result<Vec<Value>, TriggerError> {
        if !delta.is_finite() || !hp_pct.is_finite() {
            return Err(TriggerError::Invalid);
        }
        let extra = &self.data["extra"];
        let mut out = Vec::new();
        if self.data["effect"] == "hpPctTrigger" {
            let low = extra["lowHpPct"].as_f64().is_some_and(|n| hp_pct <= n);
            let high = extra["upHpPct"].as_f64().is_some_and(|n| hp_pct >= n);
            if low || high {
                let rate = extra["rate"].as_f64().unwrap_or(0.0);
                let success = if rate == 0.0 {
                    true
                } else {
                    let value = roll
                        .filter(|r| r.is_finite() && *r >= 0.0 && *r < 1.0)
                        .ok_or(TriggerError::Invalid)?;
                    value < rate
                };
                out.push(json!(["clear"]));
                if success {
                    out.push(json!(["activate", extra["buffIds"]]));
                }
            }
        } else if delta <= 0.0 {
            let new = self.cost_hp + delta.abs();
            if new > self.threshold {
                self.cost_hp = 0.0;
                out.push(json!(["activate", extra["buffIds"]]));
            } else {
                self.cost_hp = new;
            }
        }
        Ok(out)
    }
}
