//! Battle formula pieces ported from the recovered client. A full battle engine
//! still needs targeting, buffs, skills, timers, and state transitions.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum FormulaError {
    Invalid,
}
fn num(v: &Value, key: &str) -> Result<f64, FormulaError> {
    v[key]
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or(FormulaError::Invalid)
}
fn flag(v: &Value, key: &str) -> bool {
    crate::combat_truth::truth(&v[key])
}
/// Equivalent of calReboundDamage with an already drawn random value.
pub fn rebound(
    attacker: &Value,
    defender: &Value,
    damage: f64,
    source_damage: f64,
    battle_type: &str,
    ignore_invincible: bool,
    random: f64,
) -> Result<Value, FormulaError> {
    if !damage.is_finite() || !source_damage.is_finite() || !random.is_finite() {
        return Err(FormulaError::Invalid);
    }
    let ratio = num(defender, "reboundDmgRate")?;
    let shield = num(defender, "reboundDmgHp")?;
    let miss = num(attacker, "missReboundRate")?;
    let mut dealt = damage;
    let mut reflected = if source_damage == 0.0 {
        damage
    } else {
        source_damage
    } * ratio;
    if dealt > 1.0 {
        dealt *= 1.0 - ratio;
        if dealt < 0.0 {
            dealt = 0.0
        }
    }
    let remaining = shield - dealt;
    dealt = if remaining > 0.0 { 0.0 } else { -remaining };
    let leftover = if remaining < 0.0 { 0.0 } else { remaining };
    let additional = shield - leftover;
    reflected += additional;
    if ["TAIL", "BOSS", "GUILD_BOSS", "SMAP"].contains(&battle_type) {
        reflected = 0.0
    }
    if flag(defender, "invincible") && !ignore_invincible {
        dealt = 0.0
    }
    if flag(attacker, "invincible") {
        reflected = 0.0
    }
    if random < miss {
        reflected = 0.0
    }
    Ok(json!({"damage":dealt,"reboundDmg":reflected,"addReboundDmg":additional}))
}
#[derive(Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
pub fn in_range(a: Point, b: Point, radius: f64) -> bool {
    let x = a.x - b.x;
    let y = a.y - b.y;
    x * x + y * y <= radius * radius
}
pub fn in_range_x(a: Point, b: Point, radius: f64) -> bool {
    (a.x - b.x).abs() <= radius
}
pub fn in_range_y(a: Point, b: Point, radius: f64) -> bool {
    (a.y - b.y).abs() <= radius
}
pub fn in_range_x_half(a: Point, b: Point, radius: f64, left: bool) -> bool {
    let x = b.x - a.x;
    if left {
        x < 0.0 && x >= -radius
    } else {
        x > 0.0 && x <= radius
    }
}
pub fn distance(a: Point, b: Point) -> f64 {
    let x = b.x - a.x;
    let y = b.y - a.y;
    (x * x + y * y).sqrt()
}

/// Port of the original `calDamage`; combatant values must come from trusted
/// battle state. `defender` carries shield hit points and shield buff maps.
pub fn damage_with(
    attacker: &Value,
    defender: &mut Value,
    skill: &Value,
    ctx: &Value,
    random: &mut impl FnMut() -> f64,
) -> Result<Value, FormulaError> {
    let data = &skill["data"];
    let kind = num(skill, "kindId")?;
    let level = num(skill, "level")?;
    let attack = num(data, "attackType")? as i64;
    if !(1..=3).contains(&attack) {
        return Err(FormulaError::Invalid);
    }
    let mut base = num(attacker, "attackValue")? * num(data, "atkPer")?
        + (num(data, "initVal")? + level * num(data, "valGrowth")?);
    let battle = ctx["battle"].as_str().ok_or(FormulaError::Invalid)?;
    if attack == 3 {
        if ["SMAP", "EXPEDITION"].contains(&battle) && num(attacker, "teamId")? == 1.0 {
            base *= 1.5
        }
        if ["ARENA_PK", "PRACTICE"].contains(&battle) {
            base *= 1.45
        }
        return Ok(json!({"damage":base,"isRecover":true}));
    }
    let mut def = if attack == 2 {
        num(defender, "magicDefenceValue")?
    } else {
        num(defender, "defenceValue")?
    };
    let mut hit = if attack == 2 {
        num(defender, "hitMdmgRate")?
    } else {
        num(defender, "hitDmgRate")?
    };
    let ignore = data["ignoreDefRate"].as_f64().unwrap_or(0.0);
    if ignore != 0.0 {
        def -= def * ignore
    }
    if flag(data, "isMustHit") && hit < 1.0 {
        hit = 1.0
    }
    let expected = num(ctx, "expectDef")?;
    let d = def - expected;
    let mut value = base * (1.0 - d / (d.abs() + expected));
    if value <= 0.0 {
        value = 1.0
    }
    if let Some(buff) = defender["buffs"]["hitDmgRate"]
        .as_array()
        .and_then(|v| v.first())
    {
        let cond = num(&buff["data"]["extra"], "ifVal")?;
        let change = num(&buff["data"]["extra"], "val")? + num(buff, "growthVal")?;
        let ratio = value / num(defender, "maxHp")?;
        if (cond < 0.0 && ratio < cond.abs()) || (cond >= 0.0 && ratio > cond.abs()) {
            hit -= change
        }
        if hit < 0.0 {
            hit = 0.0
        }
    }
    let init = num(attacker, "initSkillId")? == kind;
    if init {
        value += num(attacker, "extraInitAtkDmg")?
    }
    value += num(data, "initVal")? + level * num(data, "valGrowth")?;
    let mut bonuses = [0.0, 0.0];
    for (index, (who, key)) in [
        (&*attacker, "addSkillDmgRate"),
        (&*defender, "addHitSkillDmgRate"),
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(buffs) = who["buffs"][key].as_array() {
            for buff in buffs {
                let extra = &buff["data"]["extra"];
                if extra["skillIds"].as_array().is_some_and(|a| {
                    a.iter()
                        .any(|v| v.as_f64() == Some(num(data, "kindId").unwrap_or(f64::NAN)))
                }) {
                    bonuses[index] += num(extra, "val")? / 100.0;
                }
            }
        }
    }
    value *= 1.0 + bonuses[0] + bonuses[1];
    let old_damage = value;
    value += num(attacker, "extraAtkDmg")?;
    value += num(defender, "extraHitDmg")?;
    value *= hit;
    value *= 1.0 - num(defender, "soulHitDmgRate")?;
    let mut rate = (num(attacker, "addDmgRate")? - num(defender, "ignoreAddDmgRate")?).max(0.0);
    rate = (rate + (num(attacker, "addDmgRate2")? - num(defender, "ignoreAddDmgRate2")?)).max(0.0);
    rate = (rate
        + (num(attacker, "atkDmgRate")?
            - num(defender, "redHitDmgRate")?
            - num(defender, "addRecoverHpRedHitDmgRate")?))
    .max(0.0);
    if init {
        rate += num(attacker, "skill0AddDmgRate")?
    }
    rate += (num(attacker, "soulAddDmgRate")? - num(defender, "ignoreSoulAddDmgRate")?).max(0.0);
    value *= rate;
    if let Some(pcts) = data["hpPctDmgRate"].as_object() {
        let mut bonus = 0.0;
        let hp = num(defender, "hpPct")?;
        for (k, v) in pcts {
            let threshold = k.parse::<f64>().map_err(|_| FormulaError::Invalid)?;
            let amount = v.as_f64().ok_or(FormulaError::Invalid)?;
            if threshold > 0.0 && hp > threshold || threshold < 0.0 && hp < threshold.abs() {
                bonus += amount
            }
        }
        value += value * bonus;
    }
    let expected_crit = num(ctx, "expectCrit")?;
    let mut crit = (0.1 * num(attacker, "crit")? / (2.1 * expected_crit + 200.0)).max(0.0);
    crit += num(data, "extraCrit")? / 100.0;
    crit += num(attacker, "extraCritRate")?;
    crit += num(attacker, "critRate")?;
    crit -= num(defender, "ignoreCritRate")?;
    let forced = data["hpPctCrit"].as_f64().unwrap_or(0.0);
    let hp = num(defender, "hpPct")?;
    if forced > 0.0 && hp > forced || forced < 0.0 && hp < forced.abs() {
        crit = 1.0
    }
    let is_crit = random() < crit;
    if is_crit {
        value *= num(attacker, "critDmgRate")?
            + data["extraCritDmgRate"].as_f64().unwrap_or(0.0)
            + num(attacker, "addCritDmgRate")?
    }
    if num(defender, "shieldHp")? > 0.0 {
        value *= num(defender, "shieldHitDmgRate")?
    }
    let mut immune: Option<&str> = None;
    let shield_key = match attack {
        1 => Some(("defShieldHp", "atk")),
        2 => Some(("mDefShieldHp", "matk")),
        _ => None,
    };
    let mut shield = 0.0;
    if let Some((key, label)) = shield_key {
        shield = num(defender, key)?;
        reduce_shield(defender, key, value)?;
        immune = Some(label);
    }
    if shield > 0.0 {
        value += value * num(attacker, "atkShieldExtDmgRate")?
    }
    shield -= value;
    value = if shield > 0.0 { 0.0 } else { -shield };
    if shield < 0.0 {
        immune = None
    }
    let mut shield = num(defender, "shieldHp")?;
    reduce_shield(defender, "shieldHp", value)?;
    shield -= value;
    value = if shield > 0.0 { 0.0 } else { -shield };
    if immune.is_none() && value == 0.0 {
        immune = Some("all")
    }
    let link = if value > 0.0 {
        value * num(defender, "linkDmgRate")?
    } else {
        0.0
    };
    let de_link = if value > 0.0 {
        value * num(defender, "deLinkDmgRate")?
    } else {
        0.0
    };
    value -= link;
    if value <= 0.0 && immune.is_none() {
        value = 1.0
    }
    let mut heal = if init {
        (value * num(attacker, "dmg2HpRate")?).ceil()
    } else {
        (value * num(attacker, "skillDmg2HpRate")?).ceil()
    };
    let heal_rate = data["dmg2HpRate"].as_f64().unwrap_or(0.0);
    if heal_rate != 0.0 {
        heal += (value * heal_rate).ceil()
    }
    heal = (heal * (1.0 - num(defender, "unDmg2HpRate")?)).max(0.0);
    if init && flag(defender, "immuneInitDmg") {
        value = 0.0
    }
    if value > 1.0 && random() < num(defender, "dmgBe1Rate")? {
        value = 1.0
    }
    Ok(
        json!({"oldDamage":old_damage.ceil(),"damage":value.ceil(),"linkDmg":link,"deLinkDmg":de_link,"addHp":heal,"isCrit":is_crit,"immuneType":immune}),
    )
}
pub(crate) fn reduce_shield(
    defender: &mut Value,
    key: &str,
    amount: f64,
) -> Result<(), FormulaError> {
    let hp = num(defender, key)?;
    if hp <= 0.0 {
        return Ok(());
    }
    defender[key] = json!((hp - amount).max(0.0));
    let map_key = format!("{key}BuffMap");
    if let Some(map) = defender.get_mut(&map_key).and_then(Value::as_object_mut) {
        let mut remain = amount;
        let keys = map.keys().cloned().collect::<Vec<_>>();
        for key in keys {
            let buff = map.get_mut(&key).ok_or(FormulaError::Invalid)?;
            let previous = num(&buff["statusData"], "val")?;
            let left = previous - remain;
            remain = if left > 0.0 { 0.0 } else { -left };
            buff["statusData"]["val"] = json!(left.max(0.0));
            if left <= 0.0 {
                map.shift_remove(&key);
            }
            if remain == 0.0 {
                break;
            }
        }
    }
    Ok(())
}
