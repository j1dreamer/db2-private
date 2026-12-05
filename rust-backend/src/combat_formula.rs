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
    v[key].as_bool().unwrap_or(false)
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
