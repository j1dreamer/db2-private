//! Planning of buff activation in original iteration order. The engine executes
//! the returned use commands and dispatches the final activatePassive event.
use serde_json::{json, Map, Value};
#[derive(Debug)]
pub enum ActivateError {
    Invalid,
}
fn truth(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|n| n != 0.0),
        Value::String(value) => !value.is_empty(),
        _ => true,
    }
}
/// Cached lookup matching the game data API: later rows replace earlier rows.
pub struct BuffCatalog<'a> {
    rows: std::collections::HashMap<i64, &'a Value>,
}
impl<'a> BuffCatalog<'a> {
    pub fn new(table: &'a [Value]) -> Self {
        let mut rows = std::collections::HashMap::with_capacity(table.len());
        for row in table {
            if let Some(id) = row["kindId"].as_i64() {
                rows.insert(id, row);
            }
        }
        Self { rows }
    }
    /// Resolve IDs and inline definitions in their original order.
    pub fn resolve(&self, entries: &[Value]) -> Result<Vec<Value>, ActivateError> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.is_number() {
                let number = entry.as_f64().ok_or(ActivateError::Invalid)?;
                if !number.is_finite()
                    || number.fract() != 0.0
                    || number < i64::MIN as f64
                    || number >= i64::MAX as f64
                {
                    return Err(ActivateError::Invalid);
                }
                out.push(
                    (*self
                        .rows
                        .get(&(number as i64))
                        .ok_or(ActivateError::Invalid)?)
                    .clone(),
                );
            } else if entry.is_object() {
                out.push(entry.clone());
            } else {
                return Err(ActivateError::Invalid);
            }
        }
        Ok(out)
    }
}
/// Resolve numeric buff IDs against the shipped buff table, preserving inline
/// definitions and order. Reuse `BuffCatalog` for repeated lookups.
pub fn resolve_definitions(
    entries: &[Value],
    table: &[Value],
) -> Result<Vec<Value>, ActivateError> {
    BuffCatalog::new(table).resolve(entries)
}
/// Buff definitions have already been resolved from the game tables. A roll is
/// consumed only when the buff's hit rate is positive. IDs include missed buffs.
/// This batch helper assumes buff callbacks do not consume intervening random
/// values; use `ActivationSequence` for real interleaved effect execution.
pub fn plan(
    target: &Value,
    attacker: &Value,
    definitions: &[Value],
    skill: &Value,
    level: &Value,
    next_id: u64,
    rolls: &[f64],
) -> Result<Value, ActivateError> {
    if target["entityId"].is_null() || attacker["entityId"].is_null() {
        return Err(ActivateError::Invalid);
    }
    let mut recipient = target["entityId"].clone();
    let mut infos = Map::new();
    let mut commands = Vec::new();
    let mut used = 0usize;
    let mut id = next_id;
    for entry in definitions {
        let mut data = entry.clone();
        let obj = data.as_object_mut().ok_or(ActivateError::Invalid)?;
        obj.insert("skillData".into(), skill.clone());
        obj.insert("skillLevel".into(), level.clone());
        let hit = data["hitRate"]
            .as_f64()
            .filter(|v| *v != 0.0)
            .or_else(|| data["extra"]["hitRate"].as_f64())
            .unwrap_or(0.0);
        if !hit.is_finite() {
            return Err(ActivateError::Invalid);
        }
        let hit_success = if hit > 0.0 {
            let roll = *rolls
                .get(used)
                .filter(|v| v.is_finite() && **v >= 0.0 && **v < 1.0)
                .ok_or(ActivateError::Invalid)?;
            used += 1;
            roll < hit
        } else {
            true
        };
        if hit_success {
            if truth(&data["isAttacker"]) {
                recipient = attacker["entityId"].clone()
            }
            let key = match &recipient {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(ActivateError::Invalid),
            };
            let mut item = Map::new();
            for k in ["kindId", "effectId", "wordId"] {
                if let Some(v) = data.get(k) {
                    item.insert(k.into(), v.clone());
                }
            }
            infos
                .entry(key)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or(ActivateError::Invalid)?
                .push(json!({"buffId":id,"hited":true,"interrupt":false,"data":item}));
            commands.push(json!(["use", id, recipient, attacker["entityId"], data]));
        }
        id = id.checked_add(1).ok_or(ActivateError::Invalid)?;
    }
    Ok(
        json!({"commands":commands,"recipient":recipient,"buffInfos":infos,"nextId":id,"rollsUsed":used}),
    )
}

/// Incremental activation preserves interleaving: a buff may consume random
/// numbers or change battle state before the next buff's hit roll is drawn.
pub struct ActivationSequence {
    definitions: Vec<Value>,
    index: usize,
    attacker: Value,
    recipient: Value,
    skill: Value,
    level: Value,
    next_id: u64,
    infos: Map<String, Value>,
}
impl ActivationSequence {
    pub fn new(
        target: Value,
        attacker: Value,
        definitions: Vec<Value>,
        skill: Value,
        level: Value,
        next_id: u64,
    ) -> Result<Self, ActivateError> {
        if target["entityId"].is_null() || attacker["entityId"].is_null() {
            return Err(ActivateError::Invalid);
        }
        Ok(Self {
            definitions,
            index: 0,
            attacker,
            recipient: target["entityId"].clone(),
            skill,
            level,
            next_id,
            infos: Map::new(),
        })
    }
    pub fn is_done(&self) -> bool {
        self.index == self.definitions.len()
    }
    /// True when the next definition needs a random roll. The caller samples
    /// only after applying the preceding command and its nested callbacks.
    pub fn needs_roll(&self) -> Result<bool, ActivateError> {
        let data = self
            .definitions
            .get(self.index)
            .ok_or(ActivateError::Invalid)?;
        let hit = data["hitRate"]
            .as_f64()
            .filter(|v| *v != 0.0)
            .or_else(|| data["extra"]["hitRate"].as_f64())
            .unwrap_or(0.0);
        if !hit.is_finite() {
            return Err(ActivateError::Invalid);
        }
        Ok(hit > 0.0)
    }
    /// Returns one use command, or None on a miss. IDs advance on misses too.
    pub fn step(&mut self, roll: Option<f64>) -> Result<Option<Value>, ActivateError> {
        let definition = self
            .definitions
            .get(self.index)
            .ok_or(ActivateError::Invalid)?;
        let rolls: Vec<f64> = roll.into_iter().collect();
        let outcome = plan(
            &json!({"entityId":self.recipient}),
            &self.attacker,
            std::slice::from_ref(definition),
            &self.skill,
            &self.level,
            self.next_id,
            &rolls,
        )?;
        let groups = outcome["buffInfos"]
            .as_object()
            .ok_or(ActivateError::Invalid)?;
        for (key, group) in groups {
            self.infos
                .entry(key.clone())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or(ActivateError::Invalid)?
                .extend(
                    group
                        .as_array()
                        .ok_or(ActivateError::Invalid)?
                        .iter()
                        .cloned(),
                );
        }
        self.recipient = outcome["recipient"].clone();
        self.next_id = outcome["nextId"].as_u64().ok_or(ActivateError::Invalid)?;
        self.index += 1;
        Ok(outcome["commands"]
            .as_array()
            .ok_or(ActivateError::Invalid)?
            .first()
            .cloned())
    }
    /// Returns the final recipient, accumulated metadata, and next available ID.
    pub fn finish(self) -> Result<Value, ActivateError> {
        if !self.is_done() {
            return Err(ActivateError::Invalid);
        }
        Ok(json!({"recipient":self.recipient,"buffInfos":self.infos,"nextId":self.next_id}))
    }
}
#[cfg(test)]
mod sequence_tests {
    use super::*;
    #[test]
    fn preserves_sticky_recipient_and_missed_ids() {
        let defs = vec![
            json!({"kindId":1,"extra":{},"isAttacker":true}),
            json!({"kindId":2,"extra":{"hitRate":0.5}}),
            json!({"kindId":3,"extra":{}}),
        ];
        let mut s = ActivationSequence::new(
            json!({"entityId":1}),
            json!({"entityId":2}),
            defs,
            json!({}),
            json!(1),
            10,
        )
        .unwrap();
        assert!(!s.needs_roll().unwrap());
        assert_eq!(s.step(None).unwrap().unwrap()[2], 2);
        assert!(s.needs_roll().unwrap());
        assert!(s.step(Some(0.9)).unwrap().is_none());
        assert_eq!(s.step(None).unwrap().unwrap()[1], 12);
        let out = s.finish().unwrap();
        assert_eq!(out["recipient"], 2);
        assert_eq!(out["buffInfos"]["2"].as_array().unwrap().len(), 2);
        assert_eq!(out["nextId"], 13);
    }
    #[test]
    fn missing_roll_does_not_advance_sequence() {
        let mut s = ActivationSequence::new(
            json!({"entityId":1}),
            json!({"entityId":2}),
            vec![json!({"extra":{"hitRate":0.5}})],
            json!({}),
            json!(1),
            1,
        )
        .unwrap();
        assert!(s.step(None).is_err());
        assert!(!s.is_done());
        assert!(s.step(Some(0.1)).unwrap().is_some());
    }
}
#[cfg(test)]
mod table_tests {
    use super::*;
    #[test]
    fn shipped_numeric_attacker_flags_and_table_ids_work() {
        let table = crate::catalog::table(std::path::Path::new("../tables"), "buff").unwrap();
        let row = table.iter().find(|v| v["isAttacker"] == 1).unwrap();
        let id = row["kindId"].clone();
        let resolved = resolve_definitions(&[id.clone()], &table).unwrap();
        assert_eq!(resolved[0]["kindId"], id);
        let out = plan(
            &json!({"entityId":1}),
            &json!({"entityId":2}),
            &resolved,
            &json!({}),
            &json!(1),
            1,
            &[0.0],
        )
        .unwrap();
        assert_eq!(out["recipient"], 2);
    }
    #[test]
    fn unknown_definitions_fail_and_duplicates_use_last_row() {
        let entries = vec![json!(9)];
        assert!(resolve_definitions(&entries, &[]).is_err());
        let table = [json!({"kindId":9,"v":1}), json!({"kindId":9,"v":2})];
        assert_eq!(resolve_definitions(&entries, &table).unwrap()[0]["v"], 2);
    }
}
