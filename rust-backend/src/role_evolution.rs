//! Hero reset and evolution actions with preserved refund ledgers.
use crate::{
    catalog, inventory,
    rewards::Rewards,
    role_recalc::{learn_skills, Recalculator},
};
use rand::Rng;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum EvolutionError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct Evolution {
    souls: HashMap<i64, i64>,
    skills: HashMap<i64, Value>,
    calc: Recalculator,
}
impl Evolution {
    pub fn load(root: &Path) -> Result<Self, EvolutionError> {
        let mut souls = HashMap::new();
        for r in catalog::table(root, "soul").map_err(|_| EvolutionError::Data)? {
            souls
                .entry(num(&r, "classId")?)
                .or_insert(num(&r, "kindId")?);
        }
        let mut skills = HashMap::new();
        for r in catalog::table(root, "fightSkill").map_err(|_| EvolutionError::Data)? {
            if let Some(id) = r["kindId"].as_i64() {
                skills.entry(id).or_insert(r);
            }
        }
        Ok(Self {
            souls,
            skills,
            calc: Recalculator::load(root).map_err(|_| EvolutionError::Data)?,
        })
    }
    pub fn apply_with(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, EvolutionError> {
        let idx = index(args.get("teamIndex").ok_or(EvolutionError::Invalid)?)?.to_string();
        let mut p = player.clone();
        let mut role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&idx))
            .cloned()
            .ok_or(EvolutionError::Invalid)?;
        let original = role.clone();
        let basis = num(&role, "idx")?.to_string();
        let entity = rewards
            .entities
            .get(num(&role, "kindId")?)
            .map_err(|_| EvolutionError::Data)?;
        let cfg = rewards
            .entities
            .constants()
            .pointer("/server/ROLE/CONSTS")
            .ok_or(EvolutionError::Data)?;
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
                .ok_or(EvolutionError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = base;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let mut temp = Map::new();
        match action {
            "evolveRole" => {
                let next = entity["evolutionRoleId"]
                    .as_i64()
                    .filter(|n| *n != 0)
                    .ok_or(EvolutionError::Locked)?;
                let slots = rewards
                    .entities
                    .constants()
                    .pointer("/server/EQUIPMENTS/CONSTS/EVL_ITEM_TYPES")
                    .and_then(Value::as_array)
                    .ok_or(EvolutionError::Data)?;
                let color = num(entity, "color")?;
                for slot in slots {
                    let key = slot.as_str().ok_or(EvolutionError::Data)?;
                    let equipment = role["equipments"].get(key).ok_or(EvolutionError::Data)?;
                    let row = rewards
                        .entities
                        .get(num(equipment, "kindId")?)
                        .map_err(|_| EvolutionError::Data)?;
                    if num(row, "color")? != color + 1 {
                        return Err(EvolutionError::Locked);
                    }
                }
                let newrow = rewards
                    .entities
                    .get(next)
                    .map_err(|_| EvolutionError::Data)?;
                let needed = cfg["EVOLVE_COLOR_NEED_STAR_MAP"]
                    .get(num(newrow, "color")?.to_string())
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if num(&role, "star")? < needed {
                    return Err(EvolutionError::Locked);
                }
                role["kindId"] = json!(next);
                temp.insert("preRole".into(), original);
            }
            "increaseEvolveSkillSuccessRate" | "evolveRoleSkill" => {
                let times = num(&role, "evolveSkillRateIncreaseTimes")?;
                if times < 0 {
                    return Err(EvolutionError::Data);
                }
                let base = cfg["EVOLVE_SKILL_RATE"]
                    .as_f64()
                    .ok_or(EvolutionError::Data)?;
                let step = cfg["EVOLVE_SKILL_INCREASE_RATE"]
                    .as_f64()
                    .ok_or(EvolutionError::Data)?;
                let rate = base + step * times as f64;
                if action.starts_with("increase") {
                    let costs = cfg["EVOLVE_SKILL_INCREASE_RATE_COST_GEMS"]
                        .as_array()
                        .ok_or(EvolutionError::Data)?;
                    if times as usize + 1 >= costs.len() || rate >= 1.0 - 1e-9 {
                        return Err(EvolutionError::Locked);
                    }
                    spend(
                        &mut p,
                        &basis,
                        102,
                        costs[(times + 1) as usize]
                            .as_i64()
                            .ok_or(EvolutionError::Data)?,
                        now,
                    )?;
                    role["evolveSkillRateIncreaseTimes"] = json!(times + 1);
                } else {
                    let kind = args
                        .get("skillKindId")
                        .and_then(Value::as_i64)
                        .filter(|n| (1..=1_000_000_000).contains(n))
                        .ok_or(EvolutionError::Invalid)?;
                    let entry = role["skills"]
                        .get(kind.to_string())
                        .ok_or(EvolutionError::Locked)?;
                    let skill = self.skills.get(&kind).ok_or(EvolutionError::Locked)?;
                    if !truthy(&skill["unlockDesc"]) {
                        return Err(EvolutionError::Locked);
                    }
                    let no = num(skill, "no")?;
                    let minimum = cfg["EVOLVE_SKILL_NO_LEVEL_MAP"]
                        .get(no.to_string())
                        .and_then(Value::as_i64)
                        .unwrap_or(100);
                    if num(entry, "level")? < minimum
                        || role["evolveSkillIds"]
                            .as_array()
                            .ok_or(EvolutionError::Data)?
                            .iter()
                            .any(|v| v.as_i64() == Some(kind))
                    {
                        return Err(EvolutionError::Locked);
                    }
                    let soul = *self
                        .souls
                        .get(&num(entity, "classId")?)
                        .ok_or(EvolutionError::Data)?;
                    spend(&mut p, &basis, soul, 120, now)?;
                    spend(&mut p, &basis, 85, 1, now)?;
                    let draw = below(1_000_000);
                    if draw >= 1_000_000 {
                        return Err(EvolutionError::Data);
                    }
                    let success = (draw as f64) < (rate.min(1.0) * 1_000_000.0).round_ties_even();
                    if success {
                        role["evolveSkillIds"]
                            .as_array_mut()
                            .ok_or(EvolutionError::Data)?
                            .push(json!(kind));
                    }
                    role["evolveSkillRateIncreaseTimes"] = json!(0);
                    temp.insert("isSuccess".into(), json!(success));
                }
            }
            "resetRole" => {
                let ledger = p["privateRoleInvestments"][&basis]
                    .as_array()
                    .filter(|v| !v.is_empty())
                    .cloned()
                    .ok_or(EvolutionError::Invalid)?;
                inventory::consume(&mut p, 102, num(cfg, "RESET_COST_GEM")?, now)
                    .map_err(|_| EvolutionError::Insufficient)?;
                for (k, item) in role["equipments"].as_object().ok_or(EvolutionError::Data)? {
                    if !k.starts_with("evlItem_") && item.is_object() {
                        put_item(rewards, &mut p, item, now)?;
                    }
                }
                let mut totals = Map::new();
                let mut points = 0i64;
                for entry in ledger {
                    let count = num(&entry, "count")?;
                    if entry["kindId"] == "skillPoint" {
                        p["skillPoint"] = json!(num(&p, "skillPoint")?
                            .checked_add(count)
                            .ok_or(EvolutionError::Data)?);
                        points = points.checked_add(count).ok_or(EvolutionError::Data)?;
                    } else {
                        let kind = num(&entry, "kindId")?;
                        let granted = rewards
                            .grant(
                                &mut p,
                                &[json!({"entityId":kind,"count":count,"extra":{}})],
                                now,
                            )
                            .map_err(|_| EvolutionError::Data)?;
                        for (k, v) in granted.as_object().ok_or(EvolutionError::Data)? {
                            let old = totals.get(k).and_then(Value::as_i64).unwrap_or(0);
                            totals.insert(
                                k.clone(),
                                json!(old
                                    .checked_add(v.as_i64().ok_or(EvolutionError::Data)?)
                                    .ok_or(EvolutionError::Data)?),
                            );
                        }
                    }
                }
                temp.insert("entityCountMap".into(), Value::Object(totals));
                temp.insert("getSkillPoint".into(), json!(points));
                role = p["privateRoleBases"][&basis].clone();
                p["privateRoleInvestments"][&basis] = json!([]);
            }
            _ => return Err(EvolutionError::Invalid),
        }
        learn_skills(&rewards.entities, &mut role).map_err(|_| EvolutionError::Data)?;
        p["team"]["roles"][&idx] = role;
        self.calc
            .friendships(&rewards.entities, &mut p)
            .map_err(|_| EvolutionError::Data)?;
        *player = p;
        Ok(Value::Object(temp))
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, EvolutionError> {
        let mut rng = rand::rngs::OsRng;
        self.apply_with(rewards, p, action, args, now, &mut |n| rng.gen_range(0..n))
    }
}
fn num(v: &Value, k: &str) -> Result<i64, EvolutionError> {
    v[k].as_i64().ok_or(EvolutionError::Data)
}
fn index(v: &Value) -> Result<i64, EvolutionError> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
    .filter(|n| *n >= 0)
    .ok_or(EvolutionError::Invalid)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_i64() != Some(0),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn spend(p: &mut Value, key: &str, kind: i64, count: i64, now: i64) -> Result<(), EvolutionError> {
    inventory::consume(p, kind, count, now).map_err(|_| EvolutionError::Insufficient)?;
    if count > 0 {
        p["privateRoleInvestments"][key]
            .as_array_mut()
            .ok_or(EvolutionError::Data)?
            .push(json!({"kindId":kind,"count":count,"group":"progression"}));
    }
    Ok(())
}
pub(crate) fn put_item(
    rewards: &Rewards,
    p: &mut Value,
    item: &Value,
    now: i64,
) -> Result<(), EvolutionError> {
    let kind = num(item, "kindId")?;
    let row = rewards
        .entities
        .get(kind)
        .map_err(|_| EvolutionError::Data)?;
    let limit = row["maxNum"].as_i64().ok_or(EvolutionError::Data)?;
    let bag = p["bag"].as_object_mut().ok_or(EvolutionError::Data)?;
    let mut last = bag
        .get("lastIdx")
        .and_then(Value::as_i64)
        .ok_or(EvolutionError::Data)?;
    let items = bag
        .get_mut("items")
        .and_then(Value::as_object_mut)
        .ok_or(EvolutionError::Data)?;
    if limit < 0 {
        for existing in items.values_mut() {
            let expiry = existing["expireTime"].as_i64().unwrap_or(0);
            if existing["kindId"].as_i64() == Some(kind)
                && existing.get("expireTime").unwrap_or(&Value::Null)
                    == item.get("expireTime").unwrap_or(&Value::Null)
                && (expiry == 0 || expiry >= now)
            {
                let count = num(existing, "count")?
                    .checked_add(item["count"].as_i64().unwrap_or(1))
                    .ok_or(EvolutionError::Data)?;
                existing["count"] = json!(count);
                return Ok(());
            }
        }
    }
    for key in items.keys() {
        last = last.max(key.parse::<i64>().map_err(|_| EvolutionError::Data)?)
    }
    last = last.checked_add(1).ok_or(EvolutionError::Data)?;
    let mut copy = item.clone();
    copy["idx"] = json!(last);
    copy["count"] = json!(item["count"].as_i64().unwrap_or(1));
    items.insert(last.to_string(), copy);
    bag.insert("lastIdx".into(), json!(last));
    Ok(())
}
