//! Trusted combat inputs. The deterministic combat engine itself is not ported yet.
use crate::{catalog, inventory_grant::Entities};
use serde_json::{json, Number, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
#[derive(Debug)]
pub enum CombatInputError {
    Invalid,
    Data,
}
pub struct CombatInputs {
    ships: HashMap<i64, Value>,
    roles: HashMap<i64, Value>,
}
impl CombatInputs {
    pub fn load(path: &Path) -> Result<Self, CombatInputError> {
        fn load(path: &Path, name: &str) -> Result<HashMap<i64, Value>, CombatInputError> {
            catalog::table(path, name)
                .map_err(|_| CombatInputError::Data)?
                .into_iter()
                .map(|r| Ok((r["kindId"].as_i64().ok_or(CombatInputError::Data)?, r)))
                .collect()
        }
        Ok(Self {
            ships: load(path, "ship")?,
            roles: load(path, "role")?,
        })
    }
    pub fn validate_team(
        player: &Value,
        indices: &Value,
        maximum: usize,
    ) -> Result<Vec<String>, CombatInputError> {
        let array = indices
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= maximum)
            .ok_or(CombatInputError::Invalid)?;
        let owned = player["team"]["roles"]
            .as_object()
            .ok_or(CombatInputError::Data)?;
        let mut keys = Vec::new();
        for item in array {
            let raw = match item {
                Value::String(v) => v.clone(),
                Value::Number(v) => v.to_string(),
                _ => return Err(CombatInputError::Invalid),
            };
            if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                return Err(CombatInputError::Invalid);
            }
            let n = raw
                .parse::<u64>()
                .map_err(|_| CombatInputError::Invalid)?
                .to_string();
            if !owned.contains_key(&n) || keys.contains(&n) {
                return Err(CombatInputError::Invalid);
            }
            keys.push(n);
        }
        Ok(keys)
    }
    pub fn build(
        &self,
        entities: &Entities,
        player: &Value,
        indices: &Value,
        ship_indices: &Value,
        now: i64,
    ) -> Result<Value, CombatInputError> {
        let indices = Self::validate_team(player, indices, 5)?;
        let empty = Vec::new();
        let si = if ship_indices.is_null() {
            &empty
        } else {
            ship_indices.as_array().ok_or(CombatInputError::Invalid)?
        };
        if si.len() > 3 {
            return Err(CombatInputError::Invalid);
        }
        let mut seen = HashSet::new();
        let mut ships = Vec::new();
        let mut bonus = json!({"hp":0,"atk":0,"def":0,"mdef":0});
        for idx in si {
            let key = match idx {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(CombatInputError::Invalid),
            };
            if !seen.insert(key.clone()) {
                return Err(CombatInputError::Invalid);
            }
            let item = player["bag"]["items"]
                .get(&key)
                .ok_or(CombatInputError::Invalid)?;
            let kind = item["kindId"].as_i64().ok_or(CombatInputError::Data)?;
            let row = self.ships.get(&kind).ok_or(CombatInputError::Invalid)?;
            if item
                .get("expireTime")
                .and_then(Value::as_i64)
                .is_some_and(|v| v != 0 && v < now)
            {
                return Err(CombatInputError::Invalid);
            }
            for key in ["hp", "atk", "def", "mdef"] {
                bonus[key] = add(&bonus[key], item["attr"].get(key).unwrap_or(&json!(0)))?;
            }
            ships.push(json!({"kindId":kind,"star":item.get("star").cloned().unwrap_or(json!(1)),"level":item.get("level").cloned().unwrap_or(json!(1)),"skill":{"kindId":row["skillId"],"level":item.get("skillLevel").cloned().unwrap_or(json!(1))}}));
        }
        let suit_ids = entities.constants()["server"]["STAR_SIGN"]["CONSTS"]
            ["ATTR_NAME_SUIT_SKILL_IDS_MAP"]
            .as_object()
            .ok_or(CombatInputError::Data)?;
        let mut suits: HashMap<&str, i64> = suit_ids
            .keys()
            .filter(|k| {
                !matches!(
                    k.as_str(),
                    "skipHitRate" | "hitReduceMpRate" | "ignoreUnDeBuffRate"
                )
            })
            .map(|k| (k.as_str(), 0))
            .collect();
        let mut roles = Vec::new();
        for idx in indices {
            let r = &player["team"]["roles"][&idx];
            let mut data = r["attr"].as_object().ok_or(CombatInputError::Data)?.clone();
            let mut attrs = data.clone();
            for key in ["hp", "atk", "def", "mdef"] {
                let val = add(data.get(key).unwrap_or(&json!(0)), &bonus[key])?;
                data.insert(key.into(), val.clone());
                attrs.insert(key.into(), val);
            }
            for key in ["skills", "awakeSkills"] {
                let v = &r[key];
                let list = if let Some(m) = v.as_object() {
                    m.values().cloned().collect::<Vec<_>>()
                } else {
                    v.as_array().cloned().ok_or(CombatInputError::Data)?
                };
                data.insert(key.into(), json!(list));
            }
            for (key, default) in [
                ("kindId", json!(0)),
                ("idx", json!(0)),
                ("level", json!(1)),
                ("star", json!(1)),
                ("awakeLevel", json!(0)),
                ("trainLevelMap", json!({})),
                ("evolveSkillIds", json!([])),
                ("mp", json!(0)),
            ] {
                data.insert(key.into(), r.get(key).cloned().unwrap_or(default));
            }
            if let Some(suit) = r["equipments"]["starSignSkillId"]
                .as_i64()
                .filter(|x| *x != 0)
            {
                let name = suit_ids
                    .iter()
                    .find(|(_, v)| {
                        v.as_array()
                            .is_some_and(|a| a.iter().any(|x| x.as_i64() == Some(suit)))
                    })
                    .map(|(k, _)| k.as_str());
                if name
                    .and_then(|n| suits.get(n))
                    .is_none_or(|old| *old < suit)
                {
                    data.get_mut("skills")
                        .and_then(Value::as_array_mut)
                        .ok_or(CombatInputError::Data)?
                        .push(json!({"kindId":suit,"level":0}));
                    if let Some(n) = name {
                        if let Some(v) = suits.get_mut(n) {
                            *v = suit;
                        }
                    }
                }
            }
            data.insert("attr".into(), Value::Object(attrs));
            data.insert(
                "evolveSkillCount".into(),
                json!(r
                    .get("evolveSkillIds")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len)),
            );
            let id = r["kindId"].as_i64().ok_or(CombatInputError::Data)?;
            let priority = self
                .roles
                .get(&id)
                .and_then(|v| v["positionPriority"].as_i64())
                .ok_or(CombatInputError::Data)?;
            roles.push((priority, Value::Object(data)));
        }
        roles.sort_by_key(|r| r.0);
        Ok(
            json!({"playerId":player["id"],"roles":roles.into_iter().map(|x|x.1).collect::<Vec<_>>(),"ships":ships,"skills":[]}),
        )
    }
}
fn add(a: &Value, b: &Value) -> Result<Value, CombatInputError> {
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64()) {
        if let Some(z) = x.checked_add(y) {
            return Ok(json!(z));
        }
    }
    let n = a.as_f64().ok_or(CombatInputError::Data)? + b.as_f64().ok_or(CombatInputError::Data)?;
    Ok(Value::Number(
        Number::from_f64(n).ok_or(CombatInputError::Data)?,
    ))
}
pub fn validate_records(records: &Value) -> Result<(), CombatInputError> {
    let records = records
        .as_object()
        .filter(|m| m.len() <= 2000)
        .ok_or(CombatInputError::Invalid)?;
    for (tick, actions) in records {
        if tick.is_empty()
            || !tick.bytes().all(|b| b.is_ascii_digit())
            || !tick.parse::<u64>().is_ok_and(|v| (1..=10000).contains(&v))
        {
            return Err(CombatInputError::Invalid);
        }
        let a = actions
            .as_array()
            .filter(|a| a.len() <= 100)
            .ok_or(CombatInputError::Invalid)?;
        for x in a {
            let m = x.as_object().ok_or(CombatInputError::Invalid)?;
            if !m
                .get("teamId")
                .and_then(Value::as_i64)
                .is_some_and(|v| v == 1 || v == 2)
                || !m
                    .get("skillId")
                    .and_then(Value::as_i64)
                    .is_some_and(|v| (1..=1_000_000_000).contains(&v))
            {
                return Err(CombatInputError::Invalid);
            }
        }
    }
    Ok(())
}
