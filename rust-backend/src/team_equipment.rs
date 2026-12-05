//! Hero experience and evolution-equipment upgrades.
use crate::{
    catalog, inventory,
    inventory_grant::Entities,
    role_recalc::{learn_skills, Recalculator},
};
use num_bigint::BigInt;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path, str::FromStr};
#[derive(Debug)]
pub enum TeamError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct TeamEquipment {
    exp: HashMap<i64, i64>,
    costs: HashMap<i64, i64>,
    vip: HashMap<i64, Value>,
    rules: Value,
    calc: Recalculator,
}
impl TeamEquipment {
    pub fn load(root: &Path) -> Result<Self, TeamError> {
        fn table(root: &Path, name: &str) -> Result<Vec<Value>, TeamError> {
            catalog::table(root, name).map_err(|_| TeamError::Data)
        }
        let mut exp = HashMap::new();
        for r in table(root, "experience")? {
            exp.insert(num(&r, "level")?, num(&r, "roleExp")?);
        }
        let mut costs = HashMap::new();
        for r in table(root, "cost")? {
            costs.insert(num(&r, "level")?, num(&r, "eqpUpgradeCoin")?);
        }
        let mut vip = HashMap::new();
        for r in table(root, "vip")? {
            vip.insert(num(&r, "level")?, r);
        }
        let rules = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json")).map_err(|_| TeamError::Data)?,
        )
        .map_err(|_| TeamError::Data)?;
        Ok(Self {
            exp,
            costs,
            vip,
            rules,
            calc: Recalculator::load(root).map_err(|_| TeamError::Data)?,
        })
    }
    pub fn apply(
        &self,
        entities: &Entities,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, TeamError> {
        let idx = index(args.get("teamIndex").ok_or(TeamError::Invalid)?)?.to_string();
        let mut p = player.clone();
        let mut role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&idx))
            .cloned()
            .ok_or(TeamError::Invalid)?;
        let basis = num(&role, "idx")?.to_string();
        if p.get("privateRoleBases").is_none() {
            p["privateRoleBases"] = json!({})
        }
        if p.get("privateRoleInvestments").is_none() {
            p["privateRoleInvestments"] = json!({})
        }
        if p["privateRoleBases"].get(&basis).is_none() {
            let mut b = role.clone();
            b["equipments"]
                .as_object_mut()
                .ok_or(TeamError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = b;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let mut temp = Map::new();
        if action == "useExpItem" || action == "useExpItemMax" {
            let cap = self.max_level(&p, &role)?;
            let mut level = num(&role, "level")?;
            let mut role_exp = num(&role, "experience")?;
            let mut need = -role_exp;
            for l in level..cap {
                need = need
                    .checked_add(*self.exp.get(&l).ok_or(TeamError::Data)?)
                    .ok_or(TeamError::Data)?
            }
            if level >= cap || need <= 0 {
                return Err(TeamError::Locked);
            }
            let all = action.ends_with("Max");
            let mut items = Vec::new();
            if all {
                for item in p["bag"]["items"]
                    .as_object()
                    .ok_or(TeamError::Data)?
                    .values()
                {
                    let exp = item["expireTime"].as_i64().unwrap_or(0);
                    if exp != 0 && exp < now {
                        continue;
                    }
                    let row = entities
                        .get(num(item, "kindId")?)
                        .map_err(|_| TeamError::Data)?;
                    if let Some(value) = row["extra"]["roleExp"].as_i64().filter(|n| *n != 0) {
                        items.push((value, item.clone()));
                    }
                }
                items.sort_by_key(|v| v.0);
            } else {
                let i = index(args.get("bagIndex").ok_or(TeamError::Invalid)?)?;
                let item = p["bag"]["items"]
                    .get(i.to_string())
                    .cloned()
                    .ok_or(TeamError::Invalid)?;
                let exp = item["expireTime"].as_i64().unwrap_or(0);
                if exp != 0 && exp < now {
                    return Err(TeamError::Invalid);
                }
                let row = entities
                    .get(num(&item, "kindId")?)
                    .map_err(|_| TeamError::Data)?;
                let value = row["extra"]["roleExp"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .ok_or(TeamError::Invalid)?;
                items.push((value, item));
            }
            let mut gained = 0i64;
            for (value, item) in items {
                let have = num(&item, "count")?;
                let cap_amount = (need - gained + value - 1) / value;
                let amount = if all {
                    have.min(cap_amount)
                } else {
                    args.get("itemCount")
                        .and_then(Value::as_i64)
                        .filter(|n| *n >= 1 && *n <= have && *n <= 1_000_000_000)
                        .ok_or(TeamError::Invalid)?
                        .min(cap_amount)
                };
                if amount <= 0 {
                    break;
                }
                let kind = num(&item, "kindId")?;
                let i = num(&item, "idx")?;
                take(&mut p, i, amount)?;
                ledger(&mut p, &basis, kind, amount, "experience")?;
                gained = gained
                    .checked_add(value.checked_mul(amount).ok_or(TeamError::Data)?)
                    .ok_or(TeamError::Data)?;
                if gained >= need {
                    break;
                }
            }
            if gained == 0 {
                return Err(TeamError::Insufficient);
            }
            role_exp = role_exp.checked_add(gained).ok_or(TeamError::Data)?;
            while level < cap && role_exp >= *self.exp.get(&level).ok_or(TeamError::Data)? {
                role_exp -= self.exp[&level];
                level += 1;
            }
            let next = *self.exp.get(&level).ok_or(TeamError::Data)?;
            if level >= cap {
                role_exp = role_exp.min((next - 1).max(0))
            }
            role["level"] = json!(level);
            role["experience"] = json!(role_exp);
            role["nextLevelExp"] = json!(next);
        } else if [
            "upgradeEquipment",
            "upgradeEquipmentMax",
            "upgradeAllEquipmentMax",
            "evolveEquipment",
            "evolveAllEquipment",
        ]
        .contains(&action)
        {
            let config = entities
                .constants()
                .pointer("/server/EQUIPMENTS/CONSTS")
                .ok_or(TeamError::Data)?;
            let all = config["EVL_ITEM_TYPES"].as_array().ok_or(TeamError::Data)?;
            let slots: Vec<String> = if action.contains("All") {
                all.iter()
                    .map(|v| v.as_str().map(str::to_owned).ok_or(TeamError::Data))
                    .collect::<Result<_, _>>()?
            } else {
                vec![args
                    .get("equipmentType")
                    .and_then(Value::as_str)
                    .ok_or(TeamError::Invalid)?
                    .to_string()]
            };
            if slots
                .iter()
                .any(|s| !all.iter().any(|v| v.as_str() == Some(s)))
            {
                return Err(TeamError::Invalid);
            }
            if action == "upgradeAllEquipmentMax"
                && self
                    .vip
                    .get(&num(&p["vip"], "level")?)
                    .and_then(|v| v["isUpgradeAllEquipmentMax"].as_i64())
                    .unwrap_or(0)
                    == 0
            {
                return Err(TeamError::Locked);
            }
            let role_color = num(
                entities
                    .get(num(&role, "kindId")?)
                    .map_err(|_| TeamError::Data)?,
                "color",
            )?;
            let mut changed = Vec::new();
            for slot in slots {
                let mut item = role["equipments"]
                    .get(&slot)
                    .cloned()
                    .ok_or(TeamError::Data)?;
                let row = entities
                    .get(num(&item, "kindId")?)
                    .map_err(|_| TeamError::Data)?;
                if action.starts_with("upgrade") {
                    let mut l = num(&item, "level")?;
                    let maximum = if action.ends_with("Max") {
                        num(&role, "level")?
                    } else {
                        num(&role, "level")?.min(l + 1)
                    };
                    while l < maximum {
                        let cost = *self.costs.get(&(l + 1)).ok_or(TeamError::Data)?;
                        if money(&p, "coin")? < BigInt::from(cost) {
                            break;
                        }
                        spend(&mut p, &basis, 101, cost, now)?;
                        l += 1;
                        item["level"] = json!(l);
                        if !changed.contains(&slot) {
                            changed.push(slot.clone());
                        }
                    }
                } else if let Some(next) = row["evolutionItemId"].as_i64().filter(|n| *n != 0) {
                    let nextrow = entities.get(next).map_err(|_| TeamError::Data)?;
                    if num(row, "color")? > role_color {
                        continue;
                    }
                    let ids = nextrow["requiredIds"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let counts = nextrow["requiredCounts"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let color = num(nextrow, "color")?;
                    if color < 0 {
                        return Err(TeamError::Data);
                    }
                    let coin = config["EVOLVE_COST_COINS"]
                        .get(color as usize)
                        .and_then(Value::as_i64)
                        .ok_or(TeamError::Data)?;
                    let mut enough = money(&p, "coin")? >= BigInt::from(coin);
                    for (k, n) in ids.iter().zip(&counts) {
                        if inventory::stack_count(&p, k.as_i64().ok_or(TeamError::Data)?, now)
                            .map_err(|_| TeamError::Data)?
                            < BigInt::from(n.as_i64().ok_or(TeamError::Data)?)
                        {
                            enough = false;
                        }
                    }
                    if !enough {
                        continue;
                    }
                    for (k, n) in ids.iter().zip(&counts) {
                        spend(
                            &mut p,
                            &basis,
                            k.as_i64().ok_or(TeamError::Data)?,
                            n.as_i64().ok_or(TeamError::Data)?,
                            now,
                        )?;
                    }
                    spend(&mut p, &basis, 101, coin, now)?;
                    item["kindId"] = json!(next);
                    changed.push(slot.clone());
                }
                role["equipments"][&slot] = item;
            }
            if changed.is_empty() {
                return Err(TeamError::Insufficient);
            }
            temp.insert("equipmentTypes".into(), json!(changed));
        } else {
            return Err(TeamError::Invalid);
        }
        learn_skills(entities, &mut role).map_err(|_| TeamError::Data)?;
        p["team"]["roles"][&idx] = role;
        self.calc
            .friendships(entities, &mut p)
            .map_err(|_| TeamError::Data)?;
        *player = p;
        Ok(Value::Object(temp))
    }
    /// Apply the hero XP earned from a validated stage, without spending items.
    pub(crate) fn gain_battle_exp(
        &self,
        entities: &Entities,
        player: &mut Value,
        indices: &[String],
        amount: i64,
    ) -> Result<(), TeamError> {
        if amount < 0 {
            return Err(TeamError::Invalid);
        }
        let mut p = player.clone();
        for idx in indices {
            let mut role = p["team"]["roles"]
                .get(idx)
                .cloned()
                .ok_or(TeamError::Invalid)?;
            let cap = self.max_level(&p, &role)?;
            let mut level = num(&role, "level")?;
            let mut xp = num(&role, "experience")?
                .checked_add(amount)
                .ok_or(TeamError::Data)?;
            while level < cap {
                let cost = *self
                    .exp
                    .get(&level)
                    .filter(|v| **v > 0)
                    .ok_or(TeamError::Data)?;
                if xp < cost {
                    break;
                }
                xp -= cost;
                level += 1;
            }
            let next = *self.exp.get(&level).ok_or(TeamError::Data)?;
            if level >= cap {
                xp = xp.min((next - 1).max(0));
            }
            role["level"] = json!(level);
            role["experience"] = json!(xp);
            role["nextLevelExp"] = json!(next);
            p["team"]["roles"][idx] = role;
            self.calc
                .recalculate(entities, &mut p, idx)
                .map_err(|_| TeamError::Data)?;
        }
        *player = p;
        Ok(())
    }
    fn max_level(&self, p: &Value, role: &Value) -> Result<i64, TeamError> {
        let l = num(p, "level")?;
        if l <= 10 {
            Ok(l + 5)
        } else if l < 20 {
            Ok(20)
        } else if l <= 80 {
            Ok(l)
        } else {
            let n = (num(role, "star")? + num(role, "awakeLevel")?.min(10)).min(30);
            if n < 0 {
                return Err(TeamError::Data);
            }
            self.rules["maxLevels"]
                .get(n as usize)
                .and_then(Value::as_i64)
                .ok_or(TeamError::Data)
        }
    }
}
fn num(v: &Value, k: &str) -> Result<i64, TeamError> {
    v[k].as_i64().ok_or(TeamError::Data)
}
fn index(v: &Value) -> Result<i64, TeamError> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
    .filter(|n| *n >= 0)
    .ok_or(TeamError::Invalid)
}
fn money(p: &Value, k: &str) -> Result<BigInt, TeamError> {
    BigInt::from_str(&p[k].as_number().ok_or(TeamError::Data)?.to_string())
        .map_err(|_| TeamError::Data)
}
fn ledger(p: &mut Value, key: &str, kind: i64, count: i64, group: &str) -> Result<(), TeamError> {
    p["privateRoleInvestments"][key]
        .as_array_mut()
        .ok_or(TeamError::Data)?
        .push(json!({"kindId":kind,"count":count,"group":group}));
    Ok(())
}
fn spend(p: &mut Value, key: &str, kind: i64, count: i64, now: i64) -> Result<(), TeamError> {
    inventory::consume(p, kind, count, now).map_err(|_| TeamError::Insufficient)?;
    if count > 0 {
        ledger(p, key, kind, count, "progression")?
    }
    Ok(())
}
fn take(p: &mut Value, i: i64, count: i64) -> Result<(), TeamError> {
    let items = p["bag"]["items"].as_object_mut().ok_or(TeamError::Data)?;
    let item = items.get_mut(&i.to_string()).ok_or(TeamError::Invalid)?;
    let left = num(item, "count")? - count;
    if left < 0 {
        return Err(TeamError::Insufficient);
    }
    if left == 0 {
        items.shift_remove(&i.to_string());
    } else {
        item["count"] = json!(left)
    }
    Ok(())
}
