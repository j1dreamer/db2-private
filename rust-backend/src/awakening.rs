//! Awakening attempts and rate increases, preserving refund records.
use crate::{
    catalog, inventory,
    inventory_grant::Entities,
    role_recalc::{learn_skills, Recalculator},
};
use rand::Rng;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum AwakeError {
    Invalid,
    Locked,
    MaxRate,
    Insufficient,
    Data,
}
pub struct Awakening {
    rules: Value,
    souls: HashMap<i64, i64>,
    calculator: Recalculator,
}
impl Awakening {
    pub fn load(root: &Path) -> Result<Self, AwakeError> {
        let rules = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json")).map_err(|_| AwakeError::Data)?,
        )
        .map_err(|_| AwakeError::Data)?;
        let mut souls = HashMap::new();
        for row in catalog::table(root, "soul").map_err(|_| AwakeError::Data)? {
            souls
                .entry(row["classId"].as_i64().ok_or(AwakeError::Data)?)
                .or_insert(row["kindId"].as_i64().ok_or(AwakeError::Data)?);
        }
        Ok(Self {
            rules,
            souls,
            calculator: Recalculator::load(root).map_err(|_| AwakeError::Data)?,
        })
    }
    pub fn apply_with(
        &self,
        entities: &Entities,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, AwakeError> {
        let idx = match args.get("teamIndex") {
            Some(Value::Number(n)) => n.as_i64(),
            Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                s.parse().ok()
            }
            _ => None,
        }
        .filter(|n| *n >= 0)
        .ok_or(AwakeError::Invalid)?;
        let key = idx.to_string();
        if ![
            "upgradeRoleAwakeLevel",
            "increaseAwakeLevelUpgradeSuccessRate",
        ]
        .contains(&action)
        {
            return Err(AwakeError::Invalid);
        }
        let mut p = player.clone();
        let role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&key))
            .cloned()
            .ok_or(AwakeError::Invalid)?;
        let id = field(&role, "kindId")?;
        let row = entities.get(id).map_err(|_| AwakeError::Invalid)?;
        let cfg = entities
            .constants()
            .pointer("/server/ROLE/CONSTS")
            .ok_or(AwakeError::Data)?;
        let awake = field(&role, "awakeLevel")?;
        let star = field(&role, "star")?;
        let times = field(&role, "awakeRateIncreaseTimes")?;
        if awake < 0 || times < 0 {
            return Err(AwakeError::Data);
        }
        if field(row, "group")? < field(cfg, "AWAKE_NEED_GROUP")?
            || star != field(cfg, "AWAKE_NEED_STAR")?
            || awake >= field(cfg, "MAX_AWAKE_LEVEL")?
        {
            return Err(AwakeError::Locked);
        }
        let base = cfg["UPGRADE_AWAKE_LEVEL_RATE"]
            .as_f64()
            .ok_or(AwakeError::Data)?;
        let step = cfg["UPGRADE_AWAKE_LEVEL_INCREASE_RATE"]
            .as_f64()
            .ok_or(AwakeError::Data)?;
        let rate = base + step * times as f64;
        let basis = field(&role, "idx")?.to_string();
        if p.get("privateRoleBases").is_none() {
            p["privateRoleBases"] = json!({})
        }
        if p.get("privateRoleInvestments").is_none() {
            p["privateRoleInvestments"] = json!({})
        }
        if p["privateRoleBases"].get(&basis).is_none() {
            let mut initial = role.clone();
            initial["equipments"]
                .as_object_mut()
                .ok_or(AwakeError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = initial;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let mut temp = Map::new();
        if action.starts_with("increase") {
            let costs = cfg["UPGRADE_AWAKE_LEVEL_INCREASE_RATE_COST_GEMS"]
                .as_array()
                .ok_or(AwakeError::Data)?;
            if times as usize + 1 >= costs.len() || rate >= 1.0 - 1e-9 {
                return Err(AwakeError::MaxRate);
            }
            spend(
                &mut p,
                &basis,
                102,
                costs[(times + 1) as usize]
                    .as_i64()
                    .ok_or(AwakeError::Data)?,
                now,
            )?;
            p["team"]["roles"][&key]["awakeRateIncreaseTimes"] = json!(times + 1);
        } else {
            let cost = self.rules["awakeCosts"]
                .get(awake as usize)
                .ok_or(AwakeError::Data)?;
            let soul = *self
                .souls
                .get(&field(row, "classId")?)
                .ok_or(AwakeError::Data)?;
            spend(&mut p, &basis, 101, field(cost, "coin")?, now)?;
            spend(&mut p, &basis, soul, field(cost, "soul")?, now)?;
            let draw = below(1_000_000);
            if draw >= 1_000_000 {
                return Err(AwakeError::Data);
            }
            let success = (draw as f64) < (rate.min(1.0) * 1_000_000.0).round_ties_even();
            if success {
                p["team"]["roles"][&key]["awakeLevel"] = json!(awake + 1)
            }
            p["team"]["roles"][&key]["awakeRateIncreaseTimes"] = json!(0);
            temp.insert("isSuccess".into(), json!(success));
        }
        temp.insert("preRole".into(), role);
        learn_skills(entities, &mut p["team"]["roles"][&key]).map_err(|_| AwakeError::Data)?;
        self.calculator
            .friendships(entities, &mut p)
            .map_err(|_| AwakeError::Data)?;
        *player = p;
        Ok(Value::Object(temp))
    }
    pub fn apply(
        &self,
        entities: &Entities,
        p: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, AwakeError> {
        let mut rng = rand::rngs::OsRng;
        self.apply_with(entities, p, action, args, now, &mut |n| rng.gen_range(0..n))
    }
}
fn field(v: &Value, k: &str) -> Result<i64, AwakeError> {
    v[k].as_i64().ok_or(AwakeError::Data)
}
fn spend(p: &mut Value, key: &str, kind: i64, n: i64, now: i64) -> Result<(), AwakeError> {
    inventory::consume(p, kind, n, now).map_err(|_| AwakeError::Insufficient)?;
    if n > 0 {
        p["privateRoleInvestments"][key]
            .as_array_mut()
            .ok_or(AwakeError::Data)?
            .push(json!({"kindId":kind,"count":n,"group":"progression"}));
    }
    Ok(())
}
