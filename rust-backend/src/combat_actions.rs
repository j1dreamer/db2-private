//! Battle action queue and cancellation bookkeeping; action implementations are
//! supplied by the combat engine when advancing each queued entry.
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
#[derive(Debug)]
pub enum ActionError {
    Invalid,
}
pub struct ActionManager {
    limit: usize,
    queue: VecDeque<usize>,
    map: Map<String, Value>,
    actions: Vec<Value>,
}
fn key(v: &Value) -> Result<String, ActionError> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(ActionError::Invalid),
    }
}
fn flag(v: &Value, k: &str) -> bool {
    crate::combat_truth::truth(&v[k])
}
impl ActionManager {
    pub fn new(limit: usize) -> Self {
        Self {
            limit: if limit == 0 { 1000 } else { limit },
            queue: VecDeque::new(),
            map: Map::new(),
            actions: Vec::new(),
        }
    }
    pub fn add(&mut self, action: Value) -> Result<bool, ActionError> {
        let typ = key(&action["type"])?;
        let id = key(&action["id"])?;
        if flag(&action, "singleton") {
            self.abort(&typ, &id, false)?;
            if let Some(idx) = self
                .map
                .get(&typ)
                .and_then(|v| v.get(&id))
                .and_then(Value::as_u64)
            {
                let current = &self.actions[idx as usize];
                if !flag(current, "aborted") && flag(current, "isUnStop") {
                    return Ok(false);
                }
            }
        }
        let idx = self.actions.len();
        self.actions.push(action);
        let group = self
            .map
            .entry(typ)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(ActionError::Invalid)?;
        group.insert(id, json!(idx));
        if self.queue.len() >= self.limit {
            return Ok(false);
        }
        self.queue.push_back(idx);
        Ok(true)
    }
    pub fn abort(&mut self, typ: &str, id: &str, force: bool) -> Result<bool, ActionError> {
        let Some(idx) = self
            .map
            .get(typ)
            .and_then(|v| v.get(id))
            .and_then(Value::as_u64)
        else {
            return Ok(false);
        };
        let action = self
            .actions
            .get_mut(idx as usize)
            .ok_or(ActionError::Invalid)?;
        if flag(action, "isUnStop") && !force {
            return Ok(false);
        }
        action["aborted"] = json!(true);
        self.map
            .get_mut(typ)
            .and_then(Value::as_object_mut)
            .ok_or(ActionError::Invalid)?
            .shift_remove(id);
        Ok(true)
    }
    pub fn abort_all(&mut self, id: &str) -> Result<(), ActionError> {
        for group in self.map.values() {
            if let Some(idx) = group.get(id).and_then(Value::as_u64) {
                self.actions
                    .get_mut(idx as usize)
                    .ok_or(ActionError::Invalid)?["aborted"] = json!(true);
            }
        }
        Ok(())
    }
    /// Each callback advances the corresponding action and can mark it finished.
    pub fn update(
        &mut self,
        dt: f64,
        mut advance: impl FnMut(&mut Value, f64),
    ) -> Result<(), ActionError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(ActionError::Invalid);
        }
        let count = self.queue.len();
        for _ in 0..count {
            let idx = self.queue.pop_front().ok_or(ActionError::Invalid)?;
            let action = self.actions.get_mut(idx).ok_or(ActionError::Invalid)?;
            if !flag(action, "aborted") {
                advance(action, dt);
                if flag(action, "finished") {
                    let typ = key(&action["type"])?;
                    let id = key(&action["id"])?;
                    self.map
                        .get_mut(&typ)
                        .and_then(Value::as_object_mut)
                        .ok_or(ActionError::Invalid)?
                        .shift_remove(&id);
                } else if self.queue.len() < self.limit {
                    self.queue.push_back(idx);
                }
            }
        }
        Ok(())
    }
    pub fn snapshot(&self) -> Result<Value, ActionError> {
        let mut map = Map::new();
        for (typ, group) in &self.map {
            let mut entries = Map::new();
            for (id, idx) in group.as_object().ok_or(ActionError::Invalid)? {
                let action = &self.actions[idx.as_u64().ok_or(ActionError::Invalid)? as usize];
                entries.insert(
                    id.clone(),
                    json!({"serial":action["serial"],"aborted":action["aborted"]}),
                );
            }
            map.insert(typ.clone(), Value::Object(entries));
        }
        let queue = self
            .queue
            .iter()
            .map(|idx| self.actions[*idx]["serial"].clone())
            .collect::<Vec<_>>();
        Ok(json!({"map":map,"queue":queue}))
    }
}
