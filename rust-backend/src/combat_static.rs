//! Numeric static battle effects and shield bookkeeping. MP conversion and
//! recursive activation effects are intentionally unsupported until integrated.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum StaticError {
    Invalid,
    Unsupported,
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn num(v: &Value, k: &str) -> Result<f64, StaticError> {
    v[k].as_f64()
        .filter(|x| x.is_finite())
        .ok_or(StaticError::Invalid)
}
fn hp_pct(c: &mut Value, events: &mut Vec<Value>) -> Result<(), StaticError> {
    let max = num(c, "maxHp")?;
    if max == 0.0 {
        return Err(StaticError::Invalid);
    }
    c["hpPct"] = json!((num(c, "hp")? / max * 100.0).max(0.0));
    events.push(json!(["hpPct"]));
    Ok(())
}
#[derive(Clone)]
pub struct StaticEffect {
    pub id: u64,
    pub data: Value,
    pub status: Value,
    growth: f64,
}
impl StaticEffect {
    pub fn apply(
        c: &mut Value,
        attacker: &Value,
        data: &Value,
        id: u64,
        events: &mut Vec<Value>,
    ) -> Result<Self, StaticError> {
        let mut c0 = c.clone();
        let mut data = data.clone();
        let extra = &data["extra"];
        if [
            "mp",
            "maxMpRate",
            "isNoSet",
            "useActivateIds",
            "clearActivateIds",
        ]
        .iter()
        .any(|k| truth(&extra[*k]))
        {
            return Err(StaticError::Unsupported);
        }
        let growth = extra["growth"].as_f64().unwrap_or(0.0)
            * data["skillLevel"].as_f64().ok_or(StaticError::Invalid)?;
        for (key, source) in [
            ("maxHpRateShield", &*c),
            ("attackerMaxHpRateShield", attacker),
        ] {
            if truth(&data["extra"][key]) {
                let shield = num(&data["extra"], key)? * num(source, "maxHp")?;
                let map = data["extra"].as_object_mut().ok_or(StaticError::Invalid)?;
                map.insert("shieldHp".into(), json!(shield));
                map.shift_remove(key);
            }
        }
        let extra = data["extra"]
            .as_object()
            .ok_or(StaticError::Invalid)?
            .clone();
        let symbol = extra.get("symbol").and_then(Value::as_str).unwrap_or("");
        let effect = data["effect"].as_str().ok_or(StaticError::Invalid)?;
        let mut status = json!({});
        for (key, v) in &extra {
            if ["symbol", "growth", "isUnRemove", "isNoOneTimes"].contains(&key.as_str()) {
                continue;
            }
            if ["defShieldHp", "mDefShieldHp", "shieldHp", "reboundDmgHp"].contains(&key.as_str()) {
                c0[format!("{key}BuffMap")][effect] = json!(id);
            }
            if key == "reviveMaxHpRate" {
                c0["reviveMaxHpRateBuff"] = json!(id)
            }
            if symbol == "+" || symbol == "*" {
                let val = v.as_f64().ok_or(StaticError::Invalid)? + growth;
                status["val"] = json!(val);
                let current = c0[key].as_f64().unwrap_or(0.0);
                if symbol == "+" {
                    c0[key] = json!(current + val)
                } else {
                    if val == 0.0 {
                        return Err(StaticError::Unsupported);
                    }
                    let cur = if current == 0.0 { 1.0 } else { current };
                    if ["atk", "def", "mdef", "maxHp", "hp"].contains(&key.as_str()) {
                        let basekey = format!("_{key}");
                        let old = c0[&basekey].as_f64().unwrap_or(0.0);
                        let base = if old == 0.0 { cur } else { old };
                        c0[&basekey] = json!(base);
                        c0[key] = json!(cur + base * (val - 1.0));
                    } else {
                        c0[key] = json!(cur * val);
                    }
                }
            }
            if key == "hp" {
                hp_pct(&mut c0, events)?;
            }
        }
        *c = c0;
        Ok(Self {
            id,
            data,
            status,
            growth,
        })
    }
    pub fn remove(&self, c: &mut Value, events: &mut Vec<Value>) -> Result<(), StaticError> {
        let mut c0 = c.clone();
        let extra = self.data["extra"].as_object().ok_or(StaticError::Invalid)?;
        if truth(&self.data["extra"]["isUnRemove"]) {
            return Ok(());
        }
        let symbol = self.data["extra"]["symbol"].as_str().unwrap_or("");
        let effect = self.data["effect"].as_str().ok_or(StaticError::Invalid)?;
        for key in extra.keys() {
            if ["defShieldHp", "mDefShieldHp", "shieldHp"].contains(&key.as_str()) {
                if let Some(map) = c0[format!("{key}BuffMap")].as_object_mut() {
                    map.shift_remove(effect);
                }
            }
            if ["symbol", "growth", "isNoOneTimes"].contains(&key.as_str()) {
                continue;
            }
            if symbol == "+" || symbol == "*" {
                let val = num(&self.status, "val")?;
                let current = num(&c0, key)?;
                if symbol == "+" {
                    let mut new = current - val;
                    if ["shieldHp", "defShieldHp", "mDefShieldHp", "reboundDmgHp"]
                        .contains(&key.as_str())
                        && new < 0.0
                    {
                        new = 0.0
                    }
                    if ["maxHp", "hp"].contains(&key.as_str()) && new <= 0.0 {
                        new = 1.0
                    }
                    c0[key] = json!(new)
                } else {
                    let mut new = if ["atk", "def", "mdef", "maxHp", "hp"].contains(&key.as_str()) {
                        let basekey = format!("_{key}");
                        let old = c0[&basekey].as_f64().unwrap_or(0.0);
                        let base = if old == 0.0 { current } else { old };
                        c0[&basekey] = json!(base);
                        current - base * (val - 1.0)
                    } else {
                        if val == 0.0 {
                            return Err(StaticError::Unsupported);
                        }
                        current / val
                    };
                    if new <= 0.0 {
                        new = 1.0
                    }
                    c0[key] = json!(new)
                }
            }
            if key == "hp" {
                hp_pct(&mut c0, events)?;
            }
        }
        *c = c0;
        Ok(())
    }
    pub fn growth(&self) -> f64 {
        self.growth
    }
}
