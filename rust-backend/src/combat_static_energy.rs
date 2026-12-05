//! Static buff energy effects. The original applies energy immediately and
//! reverses the stored raw value (rather than the effective capped change).
use serde_json::{json, Value};
#[derive(Debug)]
pub enum EnergyError {
    Invalid,
    Unsupported,
}
#[derive(Clone)]
pub struct EnergyEffect {
    key: String,
    symbol: String,
    pub value: f64,
    permanent: bool,
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn num(v: &Value, k: &str) -> Result<f64, EnergyError> {
    v[k].as_f64()
        .filter(|v| v.is_finite())
        .ok_or(EnergyError::Invalid)
}
impl EnergyEffect {
    pub fn apply(
        c: &mut Value,
        data: &Value,
        auto: bool,
        events: &mut Vec<Value>,
    ) -> Result<Self, EnergyError> {
        let extra = data["extra"].as_object().ok_or(EnergyError::Invalid)?;
        if extra.keys().any(|k| {
            ![
                "symbol",
                "growth",
                "mp",
                "maxMpRate",
                "isUnRemove",
                "isNoOneTimes",
            ]
            .contains(&k.as_str())
        }) {
            return Err(EnergyError::Unsupported);
        }
        let mp = truth(&data["extra"]["mp"]);
        let max = truth(&data["extra"]["maxMpRate"]);
        if mp == max {
            return Err(EnergyError::Unsupported);
        }
        let key = if mp { "mp" } else { "maxMpRate" };
        let symbol = data["extra"]["symbol"]
            .as_str()
            .filter(|s| *s == "+" || *s == "*")
            .ok_or(EnergyError::Unsupported)?
            .to_owned();
        let value = num(&data["extra"], key)?
            + data["extra"]["growth"].as_f64().unwrap_or(0.0) * num(data, "skillLevel")?;
        if symbol == "*" && value == 0.0 {
            return Err(EnergyError::Unsupported);
        }
        let mut copy = c.clone();
        if !mp && symbol == "*" {
            let old = copy[key].as_f64().unwrap_or(0.0);
            copy[key] = json!((if old == 0.0 { 1.0 } else { old }) * value)
        } else {
            let amount = if symbol == "+" {
                if mp {
                    value
                } else {
                    num(&copy, "maxMp")? * value
                }
            } else {
                num(&copy, "mp")? * (value - 1.0)
            };
            if amount > 0.0 || !truth(&copy["unReduceMp"]) {
                let op = if amount > 0.0 {
                    "recoverMp"
                } else {
                    "reduceMp"
                };
                let info =
                    crate::combat_character::apply(&mut copy, op, amount.abs(), true, false, auto)
                        .map_err(|_| EnergyError::Invalid)?;
                for event in info["actions"].as_array().ok_or(EnergyError::Invalid)? {
                    let mut event = event.clone();
                    if op == "recoverMp" && event[0] == "setMp" {
                        event.as_array_mut().ok_or(EnergyError::Invalid)?.pop();
                    }
                    events.push(event)
                }
            }
        }
        *c = copy;
        Ok(Self {
            key: key.into(),
            symbol,
            value,
            permanent: truth(&data["extra"]["isUnRemove"]),
        })
    }
    pub fn remove(&self, c: &mut Value) -> Result<(), EnergyError> {
        if self.permanent {
            return Ok(());
        }
        let mut v = num(c, &self.key)?;
        if self.symbol == "+" {
            v -= self.value
        } else {
            v /= self.value;
            if v <= 0.0 {
                v = 1.0
            }
        }
        c[&self.key] = json!(v);
        Ok(())
    }
}
