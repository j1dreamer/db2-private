//! Registration and per-tick update order for character AI brains.
use serde_json::{Map, Value};
#[derive(Debug)]
pub enum ManagerError {
    Invalid,
}
#[derive(Default)]
pub struct AiManager {
    roles: Map<String, Value>,
    mobs: Map<String, Value>,
    missiles: Map<String, Value>,
}
fn key(id: &Value) -> Result<String, ManagerError> {
    match id {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(ManagerError::Invalid),
    }
}
impl AiManager {
    /// `has_action` is provided by the brain factory; no action means no registration.
    pub fn add(&mut self, character: Value, has_action: bool) -> Result<(), ManagerError> {
        let id = key(&character["entityId"])?;
        let map = match character["type"].as_str() {
            Some("role") => &mut self.roles,
            Some("mob") => &mut self.mobs,
            Some("missile") => &mut self.missiles,
            _ => return Err(ManagerError::Invalid),
        };
        if has_action && !map.contains_key(&id) {
            map.insert(id, character);
        }
        Ok(())
    }
    pub fn remove(&mut self, id: &Value) -> Result<(), ManagerError> {
        let id = key(id)?;
        self.roles.shift_remove(&id);
        self.mobs.shift_remove(&id);
        self.missiles.shift_remove(&id);
        Ok(())
    }
    pub fn update_speed(&mut self, id: &Value, speed: f64) -> Result<(), ManagerError> {
        if !speed.is_finite() {
            return Err(ManagerError::Invalid);
        }
        let id = key(id)?;
        for map in [&mut self.roles, &mut self.mobs, &mut self.missiles] {
            if let Some(c) = map.get_mut(&id) {
                c["atkSpeedRate"] = serde_json::json!(speed);
            }
        }
        Ok(())
    }
    pub fn order(&self) -> Result<Vec<Value>, ManagerError> {
        let mut roles = crate::combat_target::ordered(&self.roles);
        for c in &roles {
            if c["atkSpeedRate"].as_f64().is_none() {
                return Err(ManagerError::Invalid);
            }
        }
        roles.sort_by(|a, b| {
            b["atkSpeedRate"]
                .as_f64()
                .unwrap()
                .total_cmp(&a["atkSpeedRate"].as_f64().unwrap())
        });
        Ok(roles
            .into_iter()
            .chain(crate::combat_target::ordered(&self.mobs))
            .chain(crate::combat_target::ordered(&self.missiles))
            .map(|v| v["entityId"].clone())
            .collect())
    }
    pub fn snapshot(&self) -> Value {
        serde_json::json!({"roles":crate::combat_target::ordered(&self.roles).iter().map(|v|v["entityId"].clone()).collect::<Vec<_>>(),"mobs":crate::combat_target::ordered(&self.mobs).iter().map(|v|v["entityId"].clone()).collect::<Vec<_>>(),"missiles":crate::combat_target::ordered(&self.missiles).iter().map(|v|v["entityId"].clone()).collect::<Vec<_>>()})
    }
}
