//! Atomic hero skill and training actions, including group-specific refunds.
use crate::{
    catalog, inventory,
    rewards::Rewards,
    role_recalc::{learn_skills, Recalculator},
};
use num_bigint::BigInt;
use serde_json::{json, Map, Value};
use std::str::FromStr;
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum TrainError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct Training {
    costs: HashMap<i64, i64>,
    souls: HashMap<i64, i64>,
    calculator: Recalculator,
}
impl Training {
    pub fn load(root: &Path) -> Result<Self, TrainError> {
        let mut costs = HashMap::new();
        for r in catalog::table(root, "cost").map_err(|_| TrainError::Data)? {
            costs.insert(num(&r, "level")?, num(&r, "skillUpgradeCoin")?);
        }
        let mut souls = HashMap::new();
        for r in catalog::table(root, "soul").map_err(|_| TrainError::Data)? {
            souls
                .entry(num(&r, "classId")?)
                .or_insert(num(&r, "kindId")?);
        }
        Ok(Self {
            costs,
            souls,
            calculator: Recalculator::load(root).map_err(|_| TrainError::Data)?,
        })
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, TrainError> {
        let idx = match args.get("teamIndex") {
            Some(Value::Number(n)) => n.as_i64(),
            Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
                s.parse().ok()
            }
            _ => None,
        }
        .filter(|n| *n >= 0)
        .ok_or(TrainError::Invalid)?
        .to_string();
        let mut p = player.clone();
        let role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&idx))
            .cloned()
            .ok_or(TrainError::Invalid)?;
        let basis = num(&role, "idx")?.to_string();
        let row = rewards
            .entities
            .get(num(&role, "kindId")?)
            .map_err(|_| TrainError::Data)?;
        let cfg = rewards
            .entities
            .constants()
            .pointer("/server/ROLE/CONSTS")
            .ok_or(TrainError::Data)?;
        if p.get("privateRoleBases").is_none() {
            p["privateRoleBases"] = json!({})
        }
        if p.get("privateRoleInvestments").is_none() {
            p["privateRoleInvestments"] = json!({})
        }
        if p["privateRoleBases"].get(&basis).is_none() {
            let mut base = role.clone();
            base["equipments"]
                .as_object_mut()
                .ok_or(TrainError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = base;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let mut temp = Map::new();
        if action == "upgradeRoleSkill" || action == "upgradeRoleAwakeSkill" {
            let kind = args
                .get("skillKindId")
                .and_then(Value::as_i64)
                .filter(|n| (1..=1_000_000_000).contains(n))
                .ok_or(TrainError::Invalid)?
                .to_string();
            let awake = action == "upgradeRoleAwakeSkill";
            let group = if awake { "awakeSkills" } else { "skills" };
            let entry = role[group].get(&kind).ok_or(TrainError::Invalid)?;
            let mut level = num(entry, "level")?;
            let max = if awake {
                num(entry, "maxLevel")?
            } else {
                num(&role, "level")?.min(num(cfg, "MAX_SKILL_LEVEL")?)
            };
            let is_max = match args.get("isMax") {
                None => false,
                Some(Value::Bool(b)) => *b,
                _ => return Err(TrainError::Invalid),
            };
            let end = if is_max { max } else { max.min(level + 1) };
            let mut changed = false;
            while level < end {
                let cost = *self
                    .costs
                    .get(&(level + if awake { 100 } else { 0 }))
                    .ok_or(TrainError::Data)?;
                let coin =
                    BigInt::from_str(&p["coin"].as_number().ok_or(TrainError::Data)?.to_string())
                        .map_err(|_| TrainError::Data)?;
                let points = num(&p, "skillPoint")?;
                if coin < BigInt::from(cost) || points < 1 {
                    break;
                }
                spend(&mut p, &basis, 101, cost, "progression", now)?;
                p["skillPoint"] = json!(points - 1);
                p["privateRoleInvestments"][&basis]
                    .as_array_mut()
                    .ok_or(TrainError::Data)?
                    .push(json!({"kindId":"skillPoint","count":1,"group":"progression"}));
                level += 1;
                p["team"]["roles"][&idx][group][&kind]["level"] = json!(level);
                changed = true;
            }
            if !changed {
                return Err(TrainError::Insufficient);
            }
        } else if ["unlockRoleTrain", "trainRole", "resetRoleTrain"].contains(&action) {
            let raw = args.get("type").ok_or(TrainError::Invalid)?;
            let typ = match raw {
                Value::Number(n) => n.as_i64(),
                Value::String(s) if cfg["TRAIN_ITEM_IDS_MAP"].get(s).is_some() => s.parse().ok(),
                _ => None,
            }
            .filter(|n| (1..=15).contains(n))
            .ok_or(TrainError::Invalid)?;
            let key = typ.to_string();
            let options = cfg["TRAIN_ITEM_IDS_MAP"]
                .get(&key)
                .and_then(Value::as_array)
                .ok_or(TrainError::Invalid)?;
            if num(&role, "awakeLevel")? < 10 {
                return Err(TrainError::Locked);
            }
            let level = role["trainLevelMap"]
                .get(&key)
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let unlocked = role["trainUnlockMap"].get(&key).is_some_and(truthy);
            let group = format!("train_{key}");
            if action == "unlockRoleTrain" {
                if unlocked
                    || typ > 1
                        && !role["trainUnlockMap"]
                            .get((typ - 1).to_string())
                            .is_some_and(truthy)
                {
                    return Err(TrainError::Locked);
                }
                let cost = &cfg["TRAIN_UNLOCK_COST"];
                spend(
                    &mut p,
                    &basis,
                    num(cost, "ID")?,
                    num(cost, "COUNT")?,
                    "progression",
                    now,
                )?;
                p["team"]["roles"][&idx]["trainUnlockMap"][&key] = json!(true);
            } else if action == "trainRole" {
                if !unlocked || level < 0 || level as usize >= options.len() {
                    return Err(TrainError::Locked);
                }
                let cost = &cfg["TRAIN_COST"];
                let soul = *self
                    .souls
                    .get(&num(row, "classId")?)
                    .ok_or(TrainError::Data)?;
                for (kind, count) in [
                    (soul, num(cost, "SOUL")?),
                    (102, num(cost, "GEM")?),
                    (101, num(cost, "COIN")?),
                    (num(&cost["STONE"], "ID")?, num(&cost["STONE"], "COUNT")?),
                ] {
                    spend(&mut p, &basis, kind, count, &group, now)?;
                }
                p["team"]["roles"][&idx]["trainLevelMap"][&key] = json!(level + 1);
            } else {
                if level <= 0 {
                    return Err(TrainError::Locked);
                }
                inventory::consume(&mut p, 102, num(cfg, "RESET_TRAIN_COST_GEM")?, now)
                    .map_err(|_| TrainError::Insufficient)?;
                let all = p["privateRoleInvestments"][&basis]
                    .as_array()
                    .cloned()
                    .ok_or(TrainError::Data)?;
                let selected: Vec<Value> = all
                    .iter()
                    .filter(|v| v["group"] == group)
                    .cloned()
                    .collect();
                if selected.is_empty() {
                    return Err(TrainError::Invalid);
                }
                let mut totals = Map::new();
                let mut points = 0i64;
                for entry in selected {
                    let count = num(&entry, "count")?;
                    if entry["kindId"] == "skillPoint" {
                        p["skillPoint"] = json!(num(&p, "skillPoint")?
                            .checked_add(count)
                            .ok_or(TrainError::Data)?);
                        points += count
                    } else {
                        let id = num(&entry, "kindId")?;
                        let got = rewards
                            .grant(
                                &mut p,
                                &[json!({"entityId":id,"count":count,"extra":{}})],
                                now,
                            )
                            .map_err(|_| TrainError::Data)?;
                        for (k, v) in got.as_object().ok_or(TrainError::Data)? {
                            let old = totals.get(k).and_then(Value::as_i64).unwrap_or(0);
                            totals.insert(
                                k.clone(),
                                json!(old
                                    .checked_add(v.as_i64().ok_or(TrainError::Data)?)
                                    .ok_or(TrainError::Data)?),
                            );
                        }
                    }
                }
                p["privateRoleInvestments"][&basis] =
                    Value::Array(all.into_iter().filter(|v| v["group"] != group).collect());
                p["team"]["roles"][&idx]["trainLevelMap"][&key] = json!(0);
                temp.insert("entityCountMap".into(), Value::Object(totals));
                temp.insert("getSkillPoint".into(), json!(points));
            }
        } else {
            return Err(TrainError::Invalid);
        }
        learn_skills(&rewards.entities, &mut p["team"]["roles"][&idx])
            .map_err(|_| TrainError::Data)?;
        self.calculator
            .friendships(&rewards.entities, &mut p)
            .map_err(|_| TrainError::Data)?;
        *player = p;
        Ok(Value::Object(temp))
    }
}
fn num(v: &Value, k: &str) -> Result<i64, TrainError> {
    v[k].as_i64().ok_or(TrainError::Data)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64() != Some(0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn spend(
    p: &mut Value,
    key: &str,
    kind: i64,
    n: i64,
    group: &str,
    now: i64,
) -> Result<(), TrainError> {
    inventory::consume(p, kind, n, now).map_err(|_| TrainError::Insufficient)?;
    if n > 0 {
        p["privateRoleInvestments"][key]
            .as_array_mut()
            .ok_or(TrainError::Data)?
            .push(json!({"kindId":kind,"count":n,"group":group}));
    }
    Ok(())
}
