//! Status-effect lifecycle for the battle engine. Nested activation IDs are
//! deliberately rejected until their recursive effect dispatcher is ported.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum StatusError {
    Invalid,
    Unsupported,
}
#[derive(Clone)]
struct Buff {
    id: u64,
    effect: String,
    status: String,
    data: Value,
    interval: Option<u64>,
    active: bool,
}
#[derive(Clone)]
pub struct StatusEffects {
    buffs: Vec<Buff>,
    next_id: u64,
    next_timer: u64,
}
impl Default for StatusEffects {
    fn default() -> Self {
        Self {
            buffs: Vec::new(),
            next_id: 1,
            next_timer: 1,
        }
    }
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
fn number(v: &Value, k: &str) -> Result<f64, StatusError> {
    v[k].as_f64().ok_or(StatusError::Invalid)
}
impl StatusEffects {
    pub fn apply(
        &mut self,
        c: &mut Value,
        data: &Value,
        events: &mut Vec<Value>,
    ) -> Result<u64, StatusError> {
        self.apply_assigned(c, data, self.next_id, events)
    }
    /// Apply an ID allocated by the battle-wide buff sequence.
    pub fn apply_assigned(
        &mut self,
        c: &mut Value,
        data: &Value,
        id: u64,
        events: &mut Vec<Value>,
    ) -> Result<u64, StatusError> {
        if id == 0 || self.buffs.iter().any(|buff| buff.id == id) {
            return Err(StatusError::Invalid);
        }
        let following = id.checked_add(1).ok_or(StatusError::Invalid)?;
        let extra = &data["extra"];
        if truth(&extra["useActivateIds"]) || truth(&extra["clearActivateIds"]) {
            return Err(StatusError::Unsupported);
        }
        let effect = data["effect"]
            .as_str()
            .ok_or(StatusError::Invalid)?
            .to_owned();
        let status = extra["status"]
            .as_str()
            .ok_or(StatusError::Invalid)?
            .to_owned();
        let overlap = data["overlapTimes"].as_u64().unwrap_or(0) as usize;
        let matches = self
            .buffs
            .iter()
            .filter(|b| b.active && b.effect == effect)
            .map(|b| b.id)
            .collect::<Vec<_>>();
        if matches.len() > overlap {
            self.clear(c, matches[0], events)?;
        }
        self.next_id = self.next_id.max(following);
        self.buffs.push(Buff {
            id,
            effect,
            status: status.clone(),
            data: data.clone(),
            interval: None,
            active: true,
        });
        c[&status] = json!(true);
        match status.as_str() {
            "confused" => events.push(json!(["setTargetNearest"])),
            "silence" => {
                if truth(&c["curSkillId"])
                    && c["curSkillId"] != c["initSkillId"]
                    && !truth(&c["curSkillUninterrupt"])
                {
                    events.push(json!(["interruptSkill"]));
                }
            }
            "repeled" | "repeled_1" => {
                let speed = if truth(&extra["walkSpeed"]) {
                    number(extra, "walkSpeed")?
                } else {
                    700.0
                };
                let distance =
                    speed * number(data, "timeout")? * if c["teamId"] == 1 { -1.0 } else { 1.0 };
                events.push(json!([
                    "move",
                    number(c, "x")? + distance,
                    number(c, "y")?,
                    true
                ]));
            }
            "terror" => {
                let distance = number(c, "walkSpeed")?
                    * number(data, "timeout")?
                    * if c["teamId"] == 1 { -1.0 } else { 1.0 };
                events.push(json!([
                    "move",
                    number(c, "x")? + distance,
                    number(c, "y")?,
                    false
                ]));
            }
            _ => (),
        }
        let timeout = number(data, "timeout")?;
        if timeout > 0.0 {
            let timer = self.next_timer;
            self.next_timer += 1;
            self.buffs.last_mut().ok_or(StatusError::Invalid)?.interval = Some(timer);
            events.push(json!(["setTimeout", timer, timeout * 1000.0]));
        }
        Ok(id)
    }
    pub fn clear(
        &mut self,
        c: &mut Value,
        id: u64,
        events: &mut Vec<Value>,
    ) -> Result<(), StatusError> {
        let Some(idx) = self.buffs.iter().position(|b| b.id == id) else {
            return Ok(());
        };
        if let Some(timer) = self.buffs[idx].interval {
            events.push(json!(["clearTimeout", timer]));
            self.expire_index(c, idx, events)?;
        }
        Ok(())
    }
    pub fn expire(
        &mut self,
        c: &mut Value,
        id: u64,
        events: &mut Vec<Value>,
    ) -> Result<(), StatusError> {
        let Some(idx) = self.buffs.iter().position(|b| b.id == id) else {
            return Ok(());
        };
        if self.buffs[idx].interval.is_some() {
            self.expire_index(c, idx, events)?;
        }
        Ok(())
    }
    fn expire_index(
        &mut self,
        c: &mut Value,
        idx: usize,
        events: &mut Vec<Value>,
    ) -> Result<(), StatusError> {
        self.buffs[idx].interval = None;
        let effect = self.buffs[idx].effect.clone();
        let status = self.buffs[idx].status.clone();
        let count = self
            .buffs
            .iter()
            .filter(|b| b.active && b.effect == effect)
            .count();
        if count <= 1 {
            c[&status] = json!(false);
            match status.as_str() {
                "confused" => events.push(json!(["setTargetNearest"])),
                "silence" => {
                    c["curSkillId"] = json!(0);
                    c["isManual"] = json!(false);
                    events.push(json!(["setCurSkill", 0]));
                }
                "repeled" | "repeled_1" => events.push(json!(["stop", true])),
                _ => (),
            }
        }
        self.buffs[idx].active = false;
        Ok(())
    }
    pub fn snapshot(&self) -> Value {
        json!(self.buffs.iter().filter(|b|b.active).map(|b|json!({"id":b.id,"effect":b.effect,"status":b.status,"interval":b.interval,"timeout":b.data["timeout"]})).collect::<Vec<_>>())
    }
}
