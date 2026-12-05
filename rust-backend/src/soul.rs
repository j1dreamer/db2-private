//! Atomic soul slot upgrades, preserving the refundable investment ledger.
use crate::{
    inventory,
    inventory_grant::Entities,
    role_recalc::{learn_skills, Recalculator},
};
use serde_json::{json, Map, Value};
use std::path::Path;
#[derive(Debug)]
pub enum SoulError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct SoulProgress {
    rules: Value,
    calculator: Recalculator,
}
impl SoulProgress {
    pub fn load(root: &Path) -> Result<Self, SoulError> {
        let rules = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json")).map_err(|_| SoulError::Data)?,
        )
        .map_err(|_| SoulError::Data)?;
        let calculator = Recalculator::load(root).map_err(|_| SoulError::Data)?;
        Ok(Self { rules, calculator })
    }
    pub fn apply(
        &self,
        entities: &Entities,
        player: &mut Value,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<(), SoulError> {
        let idx = match args.get("teamIndex") {
            Some(Value::Number(n)) => n.as_i64(),
            Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                s.parse().ok()
            }
            _ => None,
        }
        .filter(|n| *n >= 0)
        .ok_or(SoulError::Invalid)?;
        let key = idx.to_string();
        let typ = args
            .get("type")
            .and_then(Value::as_i64)
            .filter(|n| (1..=9).contains(n))
            .ok_or(SoulError::Invalid)?
            .to_string();
        let mut p = player.clone();
        let role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&key))
            .cloned()
            .ok_or(SoulError::Invalid)?;
        let id = role["kindId"].as_i64().ok_or(SoulError::Data)?;
        let row = entities.get(id).map_err(|_| SoulError::Invalid)?;
        let group = row["group"].as_i64().ok_or(SoulError::Data)?;
        let level = role["level"].as_i64().ok_or(SoulError::Data)?;
        let star = role["star"].as_i64().ok_or(SoulError::Data)?;
        let soul = role["soulLevelMap"]
            .get(&typ)
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if soul < 0 {
            return Err(SoulError::Data);
        }
        let maximum = self.rules["soulMaxLevels"]
            .get(star.to_string())
            .and_then(|v| v.get(&typ))
            .and_then(Value::as_i64)
            .ok_or(SoulError::Data)?;
        if group < 4 || level < 50 || soul >= maximum {
            return Err(SoulError::Locked);
        }
        let costs = self.rules["soulCosts"]
            .get(if group >= 5 { "1" } else { "0" })
            .and_then(|v| v.get(&typ))
            .and_then(|v| v.get(soul as usize))
            .ok_or(SoulError::Data)?;
        let ids = costs["costItemIds"].as_array().ok_or(SoulError::Data)?;
        let counts = costs["costItemCounts"].as_array().ok_or(SoulError::Data)?;
        if p.get("privateRoleBases").is_none() {
            p["privateRoleBases"] = json!({})
        }
        if p.get("privateRoleInvestments").is_none() {
            p["privateRoleInvestments"] = json!({})
        }
        let basis_key = role["idx"].as_i64().ok_or(SoulError::Data)?.to_string();
        if p["privateRoleBases"].get(&basis_key).is_none() {
            let mut base = role.clone();
            base["equipments"]
                .as_object_mut()
                .ok_or(SoulError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis_key] = base;
        }
        if p["privateRoleInvestments"].get(&basis_key).is_none() {
            p["privateRoleInvestments"][&basis_key] = json!([])
        }
        for (kind, count) in ids.iter().zip(counts) {
            let k = kind.as_i64().ok_or(SoulError::Data)?;
            let n = count.as_i64().ok_or(SoulError::Data)?;
            inventory::consume(&mut p, k, n, now).map_err(|_| SoulError::Insufficient)?;
            if n != 0 {
                p["privateRoleInvestments"][&basis_key]
                    .as_array_mut()
                    .ok_or(SoulError::Data)?
                    .push(json!({"kindId":k,"count":n,"group":"progression"}));
            }
        }
        p["team"]["roles"][&key]["soulLevelMap"][&typ] = json!(soul + 1);
        learn_skills(entities, &mut p["team"]["roles"][&key]).map_err(|_| SoulError::Data)?;
        self.calculator
            .friendships(entities, &mut p)
            .map_err(|_| SoulError::Data)?;
        *player = p;
        Ok(())
    }
}
