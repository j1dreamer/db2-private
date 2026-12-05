//! Recalculate equipped and upgraded role stats and player power.
use crate::{
    inventory_grant::Entities,
    progression::{add_attr, add_attrs, integer, number, ProgressError},
};
use serde_json::{json, Map, Value};
use std::path::Path;
pub struct Recalculator {
    factors: Value,
    friendship: Vec<Value>,
}
impl Recalculator {
    pub fn load(root: &Path) -> Result<Self, ProgressError> {
        let data: Value = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json"))
                .map_err(|_| ProgressError::Data)?,
        )
        .map_err(|_| ProgressError::Data)?;
        Ok(Self {
            factors: data["powerFactors"].clone(),
            friendship: crate::catalog::table(root, "friendship")
                .map_err(|_| ProgressError::Data)?,
        })
    }
    /// Rebuild friendship bonuses and then recalculate every owned role.
    pub fn friendships(
        &self,
        entities: &Entities,
        player: &mut Value,
    ) -> Result<(), ProgressError> {
        let roles = player
            .pointer("/team/roles")
            .and_then(Value::as_object)
            .ok_or(ProgressError::Data)?;
        let mut owned = std::collections::HashMap::new();
        for role in roles.values() {
            let id = integer(&role["kindId"])?;
            let class = integer(&entities.get(id).map_err(|_| ProgressError::Data)?["classId"])?;
            owned.insert(class, role);
        }
        let unlock = player["friendshipUnlockMap"]
            .as_object()
            .ok_or(ProgressError::Data)?;
        let mut attrs = json!({"hp":0,"atk":0,"def":0,"mdef":0});
        for row in &self.friendship {
            let id = integer(&row["kindId"])?;
            let requirements = row["requiredClassIds"]
                .as_array()
                .ok_or(ProgressError::Data)?;
            let active = unlock.get(&id.to_string()).and_then(Value::as_object);
            let mut sum = 0i64;
            let mut all = true;
            for class in requirements {
                let c = integer(class)?;
                let Some(role) = owned.get(&c) else {
                    all = false;
                    break;
                };
                if !active
                    .and_then(|v| v.get(&c.to_string()))
                    .is_some_and(|v| v == true)
                {
                    all = false;
                    break;
                }
                sum += integer(&role["star"])? - 1;
            }
            if all {
                let key = match integer(&row["type"])? {
                    1 => "hp",
                    2 => "atk",
                    3 => "def",
                    4 => "mdef",
                    _ => return Err(ProgressError::Data),
                };
                let n = integer(&row["base"])? + integer(&row["starGrowth"])? * sum;
                attrs[key] = json!(integer(&attrs[key])? + n);
            }
        }
        let keys: Vec<String> = roles.keys().cloned().collect();
        let mut copy = player.clone();
        copy["team"]["friendshipAttr"] = attrs;
        for key in keys {
            self.recalculate(entities, &mut copy, &key)?;
        }
        *player = copy;
        Ok(())
    }
    pub fn recalculate(
        &self,
        entities: &Entities,
        player: &mut Value,
        index: &str,
    ) -> Result<(), ProgressError> {
        let mut p = player.clone();
        let mut role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(index))
            .cloned()
            .ok_or(ProgressError::InvalidRole)?;
        let id = integer(&role["kindId"])?;
        let row = entities.get(id).map_err(|_| ProgressError::InvalidRole)?;
        let star = integer(&role["star"])?;
        let awake = integer(&role["awakeLevel"])?;
        let level = integer(&role["level"])?;
        let cfg = entities
            .constants()
            .pointer("/server/ROLE/CONSTS")
            .ok_or(ProgressError::Data)?;
        let growth = number(
            cfg["STAR_GROWTH"]
                .get(star.to_string())
                .ok_or(ProgressError::Data)?,
        )? + number(
            cfg["AWAKE_GROWTH"]
                .get(awake.to_string())
                .ok_or(ProgressError::Data)?,
        )?;
        let mut attrs = Map::new();
        for k in ["hit", "crit", "dodge"] {
            attrs.insert(k.into(), json!(number(&row[k])?.floor() as i64));
        }
        for (k, init, grow) in [
            ("hp", "initHp", "hpGrowth"),
            ("atk", "initAtk", "atkGrowth"),
            ("def", "initDef", "defGrowth"),
            ("mdef", "initMdef", "mdefGrowth"),
        ] {
            let g = (number(&row[grow])? * growth).floor();
            attrs.insert(grow.into(), json!(g as i64));
            attrs.insert(
                k.into(),
                json!((number(&row[init])? + g * level as f64).floor() as i64),
            );
        }
        role["initAttr"] = Value::Object(attrs.clone());
        let mut equipment_attrs = Map::new();
        for item in role["equipments"]
            .as_object_mut()
            .ok_or(ProgressError::Data)?
            .values_mut()
        {
            if item.is_object() && item["kindId"].as_i64().is_some_and(|n| n != 0) {
                let extra = effect_attrs(entities, item)?;
                add_attrs(&mut equipment_attrs, &extra)?;
            }
        }
        role["equipmentsAttr"] = Value::Object(equipment_attrs.clone());
        add_attrs(&mut attrs, &equipment_attrs)?;
        let mut sign_attr = None;
        let mut min_color = 6i64;
        let mut all = true;
        for i in 1..=4 {
            if let Some(sign) = role["equipments"].get(format!("starSignItem_{i}")) {
                if !sign.is_object() {
                    all = false;
                    break;
                }
                let data = entities
                    .get(integer(&sign["kindId"])?)
                    .map_err(|_| ProgressError::Data)?;
                let attr = data["extra"]["attr"].as_str().ok_or(ProgressError::Data)?;
                if sign_attr.as_ref().is_some_and(|v: &String| v != attr) {
                    all = false;
                    break;
                }
                sign_attr = Some(attr.to_string());
                min_color = min_color.min(integer(&data["extra"]["color"])?);
            } else {
                all = false;
                break;
            }
        }
        let suit = if all && min_color >= 3 {
            entities
                .constants()
                .pointer("/server/STAR_SIGN/CONSTS/ATTR_NAME_SUIT_SKILL_IDS_MAP")
                .and_then(|v| v.get(sign_attr.as_deref()?))
                .and_then(|v| v.get(usize::from(min_color >= 5)))
                .cloned()
                .ok_or(ProgressError::Data)?
        } else {
            Value::Null
        };
        role["equipments"]["starSignSkillId"] = suit;
        for path in ["/team/friendshipAttr", "/team/titleAttr"] {
            add_attrs(
                &mut attrs,
                p.pointer(path)
                    .and_then(Value::as_object)
                    .ok_or(ProgressError::Data)?,
            )?;
        }
        if let Some(g) = p.pointer("/guildSkill/attr").and_then(Value::as_object) {
            add_attrs(&mut attrs, g)?;
        }
        for (typ, level) in role["trainLevelMap"]
            .as_object()
            .ok_or(ProgressError::Data)?
        {
            let n = integer(level)?;
            if n < 0 {
                return Err(ProgressError::Data);
            }
            let ids = cfg["TRAIN_ITEM_IDS_MAP"]
                .get(typ)
                .and_then(Value::as_array)
                .ok_or(ProgressError::Data)?;
            for id in ids.iter().take(n as usize) {
                let key = integer(id)?.to_string();
                add_attrs(
                    &mut attrs,
                    cfg["TRAIN_ATTR_ITEM_MAP"]
                        .get(key)
                        .and_then(Value::as_object)
                        .ok_or(ProgressError::Data)?,
                )?;
            }
        }
        let souls = if integer(&row["group"])? >= 5 {
            "SOUL_TYPE_SP_ATTR_ITEM_MAP"
        } else {
            "SOUL_TYPE_ATTR_ITEM_MAP"
        };
        if let Some(map) = role.get("soulLevelMap").and_then(Value::as_object) {
            for (typ, level) in map {
                let n = integer(level)?;
                if n < 0 {
                    return Err(ProgressError::Data);
                }
                for (k, values) in cfg[souls]
                    .get(typ)
                    .and_then(Value::as_object)
                    .ok_or(ProgressError::Data)?
                {
                    add_attr(
                        &mut attrs,
                        k,
                        values.get(n as usize).ok_or(ProgressError::Data)?,
                    )?;
                }
            }
        }
        for (k, v) in [
            ("atkSpeedRate", 0.02 * (star - 5).clamp(0, 5) as f64),
            ("unDeBuffRate", 0.02 * (star - 10).clamp(0, 5) as f64),
            ("skipHitRate", 0.01 * (star - 15).max(0) as f64),
        ] {
            add_attr(&mut attrs, k, &json!(v))?;
        }
        let mut power = 0.0;
        for (k, factor) in self.factors.as_object().ok_or(ProgressError::Data)? {
            if k != "hitMaxHpRate" && k != "removeDeBuffSec" {
                power += attrs.get(k).map(number).transpose()?.unwrap_or(0.0) * number(factor)?;
            }
        }
        let hit = attrs
            .get("hitMaxHpRate")
            .map(number)
            .transpose()?
            .unwrap_or(0.0);
        if hit != 0.0 {
            power += 3000.0 * (1.0 - hit)
        }
        let rem = attrs
            .get("removeDeBuffSec")
            .map(number)
            .transpose()?
            .unwrap_or(0.0);
        if rem != 0.0 {
            power += 300.0 * (20.0 - rem)
        }
        let mut skills = 0i64;
        for group in ["skills", "awakeSkills"] {
            for skill in role[group].as_object().ok_or(ProgressError::Data)?.values() {
                skills += integer(&skill["level"])?;
            }
        }
        let evolve = role["evolveSkillIds"]
            .as_array()
            .ok_or(ProgressError::Data)?
            .len() as i64;
        role["power"] =
            json!((power + 30.0 * skills as f64 + 5000.0 * evolve as f64).floor() as i64);
        role["attr"] = Value::Object(attrs);
        p["team"]["roles"][index] = role;
        let mut total = 0i64;
        for r in p["team"]["roles"]
            .as_object()
            .ok_or(ProgressError::Data)?
            .values()
        {
            total = total
                .checked_add(r["power"].as_i64().unwrap_or(0))
                .ok_or(ProgressError::Data)?;
        }
        p["power"] = json!(total);
        *player = p;
        Ok(())
    }
}
fn effect_attrs(
    entities: &Entities,
    item: &mut Value,
) -> Result<Map<String, Value>, ProgressError> {
    let row = entities
        .get(integer(&item["kindId"])?)
        .map_err(|_| ProgressError::Data)?;
    let typ = row["type"].as_str().ok_or(ProgressError::Data)?;
    let mut out = Map::new();
    match typ {
        "evolutionItem" => {
            let effect = row["effect"].as_object().ok_or(ProgressError::Data)?;
            let level = integer(&item["level"])?;
            for (k, init, grow) in [
                ("hp", "initHp", "hpGrowth"),
                ("atk", "initAtk", "atkGrowth"),
                ("def", "initDef", "defGrowth"),
                ("mdef", "initMdef", "mdefGrowth"),
                ("hit", "initHit", "hitGrowth"),
                ("crit", "initCrit", "critGrowth"),
                ("dodge", "initDodge", "dodgeGrowth"),
            ] {
                let a = effect.get(init).map(number).transpose()?.unwrap_or(0.0);
                let b = effect.get(grow).map(number).transpose()?.unwrap_or(0.0);
                if a != 0.0 || b != 0.0 {
                    out.insert(k.into(), json!((a + b * level as f64).floor() as i64));
                }
            }
            item["attrs"] = Value::Object(out.clone());
        }
        "stone" => {
            out = row["effect"]
                .as_object()
                .ok_or(ProgressError::Data)?
                .clone()
        }
        "artifact" | "fruit" => {
            let star = integer(&item["star"])?;
            if star < 0 {
                return Err(ProgressError::Data);
            }
            let value = row["starVals"]
                .get(star as usize)
                .ok_or(ProgressError::Data)?;
            for key in row["effect"].as_object().ok_or(ProgressError::Data)?.keys() {
                out.insert(key.clone(), value.clone());
            }
        }
        "capsule" => {
            for (k, v) in row["extra"].as_object().ok_or(ProgressError::Data)? {
                if v.is_number() && k != "buildCount" && k != "composeId" {
                    out.insert(k.clone(), v.clone());
                }
            }
            let vals = entities
                .constants()
                .pointer("/server/CAPSULE/CONSTS/ATTR_VALUES_MAP")
                .ok_or(ProgressError::Data)?;
            for (k, skill) in item["skillInfo"].as_object().ok_or(ProgressError::Data)? {
                let lvl = integer(&skill["level"])?;
                if lvl < 1 {
                    return Err(ProgressError::Data);
                }
                out.insert(
                    k.clone(),
                    vals.get(k)
                        .and_then(|v| v.get((lvl - 1) as usize))
                        .cloned()
                        .ok_or(ProgressError::Data)?,
                );
            }
        }
        "starSign" => {
            let attr = row["extra"]["attr"].as_str().ok_or(ProgressError::Data)?;
            out.insert(attr.into(), item["attrValue"].clone());
        }
        _ => {}
    }
    Ok(out)
}

/// Unlock level-appropriate passive and awakening skills for an existing role.
pub fn learn_skills(entities: &Entities, role: &mut Value) -> Result<(), ProgressError> {
    let row = entities
        .get(integer(&role["kindId"])?)
        .map_err(|_| ProgressError::Data)?;
    let color = integer(&row["color"])?;
    let cfg = entities
        .constants()
        .pointer("/server/SKILL/CONSTS")
        .ok_or(ProgressError::Data)?;
    for (c, index) in cfg["UN_LOCK_COLOR"]
        .as_object()
        .ok_or(ProgressError::Data)?
    {
        if color >= c.parse::<i64>().map_err(|_| ProgressError::Data)? {
            let id = integer(
                row["skillIds"]
                    .get(integer(index)? as usize)
                    .ok_or(ProgressError::Data)?,
            )?;
            role["skills"]
                .as_object_mut()
                .ok_or(ProgressError::Data)?
                .entry(id.to_string())
                .or_insert_with(|| json!({"kindId":id,"level":1}));
        }
    }
    let awake = integer(&role["awakeLevel"])?;
    for level in 1..=awake {
        let k = level.to_string();
        let id = integer(
            cfg["UN_LOCK_AWAKE_SKILL_ID"]
                .get(&k)
                .ok_or(ProgressError::Data)?,
        )?;
        let maximum = cfg["UN_LOCK_AWAKE_SKILL_MAX_LEVEL"]
            .get(&k)
            .cloned()
            .ok_or(ProgressError::Data)?;
        let skill = role["awakeSkills"]
            .as_object_mut()
            .ok_or(ProgressError::Data)?
            .entry(id.to_string())
            .or_insert_with(|| json!({"kindId":id,"level":1}));
        skill["maxLevel"] = maximum;
    }
    Ok(())
}
