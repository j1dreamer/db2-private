//! Atomic hero star progression and breakthrough, retaining the refund ledger.
use crate::{
    catalog, inventory,
    inventory_grant::Entities,
    role_recalc::{learn_skills, Recalculator},
};
use num_bigint::BigInt;
use serde_json::{json, Map, Number, Value};
use std::str::FromStr;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
#[derive(Debug)]
pub enum StarError {
    Invalid,
    Locked,
    Insufficient,
    Data,
}
pub struct RoleStar {
    rules: Value,
    souls: HashMap<i64, i64>,
    calc: Recalculator,
}
impl RoleStar {
    pub fn load(root: &Path) -> Result<Self, StarError> {
        let rules = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json")).map_err(|_| StarError::Data)?,
        )
        .map_err(|_| StarError::Data)?;
        let mut souls = HashMap::new();
        for r in catalog::table(root, "soul").map_err(|_| StarError::Data)? {
            souls
                .entry(num(&r, "classId")?)
                .or_insert(num(&r, "kindId")?);
        }
        Ok(Self {
            rules,
            souls,
            calc: Recalculator::load(root).map_err(|_| StarError::Data)?,
        })
    }
    /// Preview on a clone or atomically upgrade as many existing heroes as possible to five stars.
    pub fn bulk_five(
        &self,
        entities: &Entities,
        player: &mut Value,
        preview: bool,
        now: i64,
    ) -> Result<Value, StarError> {
        let mut p = player.clone();
        let original_coin = big(&p["coin"])?;
        let original_gem = big(&p["gem"])?;
        let mut keys: Vec<(i64, String)> = p
            .pointer("/team/roles")
            .and_then(Value::as_object)
            .ok_or(StarError::Data)?
            .keys()
            .map(|k| Ok((k.parse::<i64>().map_err(|_| StarError::Data)?, k.clone())))
            .collect::<Result<_, StarError>>()?;
        keys.sort_by_key(|v| v.0);
        let mut changed = Vec::new();
        let mut total = 0i64;
        let mut fragments = 0i64;
        for (index, key) in keys {
            let mut role = p["team"]["roles"]
                .get(&key)
                .cloned()
                .ok_or(StarError::Data)?;
            let initial = num(&role, "star")?;
            let info = entities
                .get(num(&role, "kindId")?)
                .map_err(|_| StarError::Data)?;
            let Some(&soul) = self.souls.get(&num(info, "classId")?) else {
                continue;
            };
            while num(&role, "star")? < 5 {
                let star = num(&role, "star")?;
                if star < 1 {
                    return Err(StarError::Data);
                }
                let cost = self.rules["starCosts"]
                    .get(star as usize)
                    .ok_or(StarError::Data)?;
                let soul_cost = num(cost, "soul")?;
                let coin_cost = num(cost, "coin")?;
                let gem_cost = num(cost, "gem")?;
                if inventory::stack_count(&p, soul, now).map_err(|_| StarError::Data)?
                    < BigInt::from(soul_cost)
                    || big(&p["coin"])? < BigInt::from(coin_cost)
                    || big(&p["gem"])? < BigInt::from(gem_cost)
                {
                    break;
                }
                let basis = num(&role, "idx")?.to_string();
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
                        .ok_or(StarError::Data)?
                        .retain(|k, _| k.starts_with("evlItem_"));
                    p["privateRoleBases"][&basis] = base;
                }
                if p["privateRoleInvestments"].get(&basis).is_none() {
                    p["privateRoleInvestments"][&basis] = json!([])
                }
                for (kind, count) in [(soul, soul_cost), (101, coin_cost), (102, gem_cost)] {
                    spend(&mut p, &basis, kind, count, now)?;
                }
                role["star"] = json!(star + 1);
                p["team"]["roles"][&key] = role.clone();
                total += 1;
                fragments += soul_cost;
            }
            if num(&role, "star")? != initial {
                learn_skills(entities, &mut p["team"]["roles"][&key])
                    .map_err(|_| StarError::Data)?;
                changed.push(json!({"idx":index,"fromStar":initial,"toStar":p["team"]["roles"][&key]["star"]}));
            }
        }
        if !changed.is_empty() {
            self.calc
                .friendships(entities, &mut p)
                .map_err(|_| StarError::Data)?;
        }
        let coin_spent = original_coin - big(&p["coin"])?;
        let gem_spent = original_gem - big(&p["gem"])?;
        let role_count = changed.len();
        let result = json!({"roles":changed,"roleCount":role_count,"starsGained":total,"soulSpent":fragments,"coinSpent":Number::from_str(&coin_spent.to_string()).map_err(|_|StarError::Data)?,"gemSpent":Number::from_str(&gem_spent.to_string()).map_err(|_|StarError::Data)?});
        if !preview {
            *player = p
        }
        Ok(result)
    }
    pub fn apply(
        &self,
        entities: &Entities,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, StarError> {
        if !["upgradeRoleStar", "roleBreak"].contains(&action) {
            return Err(StarError::Invalid);
        }
        let index = idx(args.get("teamIndex").ok_or(StarError::Invalid)?)?;
        let key = index.to_string();
        let mut p = player.clone();
        let role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&key))
            .cloned()
            .ok_or(StarError::Invalid)?;
        let row = entities
            .get(num(&role, "kindId")?)
            .map_err(|_| StarError::Data)?;
        let star = num(&role, "star")?;
        let max = if num(row, "group")? == 2 { 15 } else { 20 };
        if star < 1
            || star >= max
            || action == "upgradeRoleStar" && star >= 5
            || action == "roleBreak" && star < 5
        {
            return Err(StarError::Locked);
        }
        let cost = self.rules["starCosts"]
            .get(star as usize)
            .ok_or(StarError::Data)?;
        let soul = *self
            .souls
            .get(&num(row, "classId")?)
            .ok_or(StarError::Data)?;
        let basis = num(&role, "idx")?.to_string();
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
                .ok_or(StarError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = base;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let needed = num(cost, "soul")?;
        if action == "upgradeRoleStar" {
            spend(&mut p, &basis, soul, needed, now)?;
        } else {
            let raw = args
                .get("bagIndexs")
                .and_then(Value::as_array)
                .filter(|v| !v.is_empty() && v.len() <= 500)
                .ok_or(StarError::Invalid)?;
            let mut keys = Vec::new();
            let mut unique = HashSet::new();
            for v in raw {
                let i = idx(v)?;
                if !unique.insert(i) {
                    return Err(StarError::Invalid);
                }
                keys.push(i);
            }
            let mut remaining = needed;
            for i in keys {
                let item = p
                    .pointer("/bag/items")
                    .and_then(|v| v.get(i.to_string()))
                    .cloned()
                    .ok_or(StarError::Invalid)?;
                let expiry = item["expireTime"].as_i64().unwrap_or(0);
                if expiry != 0 && expiry < now {
                    return Err(StarError::Invalid);
                }
                let kind = num(&item, "kindId")?;
                let frag = entities.get(kind).map_err(|_| StarError::Invalid)?;
                if frag["type"] != "soul" {
                    return Err(StarError::Invalid);
                }
                let class = num(frag, "classId")?;
                let mut owner = None;
                for other in p["team"]["roles"]
                    .as_object()
                    .ok_or(StarError::Data)?
                    .values()
                {
                    let info = entities
                        .get(num(other, "kindId")?)
                        .map_err(|_| StarError::Data)?;
                    if num(info, "classId")? == class {
                        owner = Some(other);
                        break;
                    }
                }
                let owner = owner.ok_or(StarError::Invalid)?;
                let self_only = cost["isSelf"].as_bool().ok_or(StarError::Data)?;
                if self_only && num(owner, "kindId")? != num(&role, "kindId")?
                    || !self_only && num(owner, "star")? < 5
                {
                    return Err(StarError::Invalid);
                }
                let amount = remaining.min(num(&item, "count")?);
                if amount <= 0 {
                    return Err(StarError::Invalid);
                }
                let items = p["bag"]["items"].as_object_mut().ok_or(StarError::Data)?;
                let left = num(&item, "count")? - amount;
                if left == 0 {
                    items.shift_remove(&i.to_string());
                } else {
                    items.get_mut(&i.to_string()).ok_or(StarError::Data)?["count"] = json!(left)
                }
                p["privateRoleInvestments"][&basis]
                    .as_array_mut()
                    .ok_or(StarError::Data)?
                    .push(json!({"kindId":kind,"count":amount,"group":"progression"}));
                remaining -= amount;
                if remaining == 0 {
                    break;
                }
            }
            if remaining > 0 {
                return Err(StarError::Insufficient);
            }
        }
        spend(&mut p, &basis, 101, num(cost, "coin")?, now)?;
        spend(&mut p, &basis, 102, num(cost, "gem")?, now)?;
        p["team"]["roles"][&key]["star"] = json!(star + 1);
        learn_skills(entities, &mut p["team"]["roles"][&key]).map_err(|_| StarError::Data)?;
        self.calc
            .friendships(entities, &mut p)
            .map_err(|_| StarError::Data)?;
        *player = p;
        Ok(json!({"preRole":role}))
    }
}
fn idx(v: &Value) -> Result<i64, StarError> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
    .filter(|n| *n >= 0)
    .ok_or(StarError::Invalid)
}
fn num(v: &Value, k: &str) -> Result<i64, StarError> {
    v[k].as_i64().ok_or(StarError::Data)
}
fn spend(p: &mut Value, key: &str, kind: i64, count: i64, now: i64) -> Result<(), StarError> {
    inventory::consume(p, kind, count, now).map_err(|_| StarError::Insufficient)?;
    if count > 0 {
        p["privateRoleInvestments"][key]
            .as_array_mut()
            .ok_or(StarError::Data)?
            .push(json!({"kindId":kind,"count":count,"group":"progression"}));
    }
    Ok(())
}

fn big(v: &Value) -> Result<BigInt, StarError> {
    BigInt::from_str(&v.as_number().ok_or(StarError::Data)?.to_string())
        .map_err(|_| StarError::Data)
}
