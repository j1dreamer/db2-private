//! Initial skill, equipment and power calculations for a newly granted role.
//! Does not yet recalculate previously upgraded or equipped roles.
use crate::{catalog, inventory_grant::Entities};
use serde_json::{json, Map, Value};
use std::path::Path;
#[derive(Debug)]
pub enum ProgressError {
    Data,
    InvalidRole,
}
pub struct InitialProgress {
    exp: Vec<Value>,
    factors: Value,
}
impl InitialProgress {
    pub fn load(root: &Path) -> Result<Self, ProgressError> {
        let exp = catalog::table(root, "experience").map_err(|_| ProgressError::Data)?;
        let rules: Value = serde_json::from_slice(
            &std::fs::read(root.join("derivedProgression.json"))
                .map_err(|_| ProgressError::Data)?,
        )
        .map_err(|_| ProgressError::Data)?;
        Ok(Self {
            exp,
            factors: rules["powerFactors"].clone(),
        })
    }
    pub fn create(
        &self,
        entities: &Entities,
        player: &Value,
        kind: i64,
        idx: i64,
        star: i64,
    ) -> Result<Value, ProgressError> {
        let row = entities.get(kind).map_err(|_| ProgressError::InvalidRole)?;
        if row["type"] != "role" {
            return Err(ProgressError::InvalidRole);
        }
        let mut role = catalog::character(std::slice::from_ref(row), &self.exp, kind, idx, star)
            .map_err(|_| ProgressError::Data)?;
        let constants = entities.constants();
        let skill_cfg = constants
            .pointer("/server/SKILL/CONSTS/UN_LOCK_COLOR")
            .and_then(Value::as_object)
            .ok_or(ProgressError::Data)?;
        let color = integer(&row["color"])?;
        for (c, index) in skill_cfg {
            if color >= c.parse::<i64>().map_err(|_| ProgressError::Data)? {
                let i = integer(index)? as usize;
                let id = integer(row["skillIds"].get(i).ok_or(ProgressError::Data)?)?;
                let skills = role["skills"].as_object_mut().ok_or(ProgressError::Data)?;
                skills
                    .entry(id.to_string())
                    .or_insert_with(|| json!({"kindId":id,"level":1}));
            }
        }
        let cfg = constants
            .pointer("/server/ROLE/CONSTS")
            .ok_or(ProgressError::Data)?;
        let growth = number(
            cfg["STAR_GROWTH"]
                .get(star.to_string())
                .ok_or(ProgressError::Data)?,
        )? + number(&cfg["AWAKE_GROWTH"]["0"])?;
        let mut attrs = Map::new();
        for key in ["hit", "crit", "dodge"] {
            attrs.insert(key.into(), json!(number(&row[key])?.floor() as i64));
        }
        for (key, init, grow) in [
            ("hp", "initHp", "hpGrowth"),
            ("atk", "initAtk", "atkGrowth"),
            ("def", "initDef", "defGrowth"),
            ("mdef", "initMdef", "mdefGrowth"),
        ] {
            let g = (number(&row[grow])? * growth).floor();
            attrs.insert(grow.into(), json!(g as i64));
            attrs.insert(key.into(), json!((number(&row[init])? + g).floor() as i64));
        }
        role["initAttr"] = Value::Object(attrs.clone());
        let mut equip_attrs = Map::new();
        for item in role["equipments"]
            .as_object_mut()
            .ok_or(ProgressError::Data)?
            .values_mut()
        {
            let id = integer(&item["kindId"])?;
            let data = entities.get(id).map_err(|_| ProgressError::Data)?;
            if data["type"] != "evolutionItem" {
                return Err(ProgressError::Data);
            }
            let effect = data["effect"].as_object().ok_or(ProgressError::Data)?;
            let mut item_attrs = Map::new();
            for (key, init, grow) in [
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
                    item_attrs.insert(key.into(), json!((a + b).floor() as i64));
                }
            }
            item["attrs"] = Value::Object(item_attrs.clone());
            add_attrs(&mut equip_attrs, &item_attrs)?;
        }
        role["equipmentsAttr"] = Value::Object(equip_attrs.clone());
        add_attrs(&mut attrs, &equip_attrs)?;
        role["equipments"]["starSignSkillId"] = Value::Null;
        for path in ["/team/friendshipAttr", "/team/titleAttr"] {
            add_attrs(
                &mut attrs,
                player
                    .pointer(path)
                    .and_then(Value::as_object)
                    .ok_or(ProgressError::Data)?,
            )?;
        }
        if let Some(guild) = player
            .pointer("/guildSkill/attr")
            .and_then(Value::as_object)
        {
            add_attrs(&mut attrs, guild)?;
        }
        let soul_key = if integer(&row["group"])? >= 5 {
            "SOUL_TYPE_SP_ATTR_ITEM_MAP"
        } else {
            "SOUL_TYPE_ATTR_ITEM_MAP"
        };
        for i in 1..10 {
            let slot = cfg[soul_key]
                .get(i.to_string())
                .and_then(Value::as_object)
                .ok_or(ProgressError::Data)?;
            for (k, values) in slot {
                let v = values.get(0).ok_or(ProgressError::Data)?;
                add_attr(&mut attrs, k, v)?;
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
        for (key, factor) in self.factors.as_object().ok_or(ProgressError::Data)? {
            if key != "hitMaxHpRate" && key != "removeDeBuffSec" {
                power += attrs.get(key).map(number).transpose()?.unwrap_or(0.0) * number(factor)?;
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
        let skills = role["skills"].as_object().ok_or(ProgressError::Data)?.len() as f64;
        role["power"] = json!((power + 30.0 * skills).floor() as i64);
        role["attr"] = Value::Object(attrs);
        Ok(role)
    }
}
pub(crate) fn number(v: &Value) -> Result<f64, ProgressError> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .ok_or(ProgressError::Data)
}
pub(crate) fn integer(v: &Value) -> Result<i64, ProgressError> {
    v.as_i64().ok_or(ProgressError::Data)
}
pub(crate) fn add_attrs(
    target: &mut Map<String, Value>,
    extra: &Map<String, Value>,
) -> Result<(), ProgressError> {
    for (k, v) in extra {
        add_attr(target, k, v)?;
    }
    Ok(())
}
pub(crate) fn add_attr(
    target: &mut Map<String, Value>,
    key: &str,
    value: &Value,
) -> Result<(), ProgressError> {
    let old = target.get(key).cloned().unwrap_or(json!(0));
    let next = if (key == "removeDeBuffSec" || key == "hitMaxHpRate") && number(value)? != 0.0 {
        if !target.contains_key(key) || number(value)? < number(&old)? {
            value.clone()
        } else {
            old
        }
    } else if let (Some(a), Some(b)) = (old.as_i64(), value.as_i64()) {
        json!(a.checked_add(b).ok_or(ProgressError::Data)?)
    } else {
        json!(number(&old)? + number(value)?)
    };
    target.insert(key.into(), next);
    Ok(())
}
