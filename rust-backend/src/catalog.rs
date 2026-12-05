//! Read shipped data tables and construct the original level-one role model.
//! The full player initializer remains unported.
use serde_json::{json, Map, Value};
use std::{fs, path::Path};

#[derive(Debug)]
pub enum CatalogError {
    InvalidName,
    UnsupportedTable,
    Io(std::io::Error),
    Json(serde_json::Error),
    Malformed,
    MissingRole,
}
impl From<std::io::Error> for CatalogError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for CatalogError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

pub fn table(root: &Path, name: &str) -> Result<Vec<Value>, CatalogError> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(CatalogError::InvalidName);
    }
    let raw: Value = serde_json::from_slice(&fs::read(root.join(format!("{name}Data.json")))?)?;
    let rows = raw.as_array().ok_or(CatalogError::Malformed)?;
    let header = rows
        .first()
        .and_then(Value::as_array)
        .ok_or(CatalogError::Malformed)?;
    let mut result = Vec::with_capacity(rows.len().saturating_sub(1));
    for row in rows.iter().skip(1) {
        let fields = row.as_array().ok_or(CatalogError::Malformed)?;
        let mut obj = Map::new();
        for (key, val) in header.iter().zip(fields) {
            obj.insert(
                key.as_str().ok_or(CatalogError::Malformed)?.to_owned(),
                val.clone(),
            );
        }
        result.push(Value::Object(obj));
    }
    if name == "smap" {
        extend_endless(&mut result)?;
    }
    Ok(result)
}
fn extend_endless(rows: &mut Vec<Value>) -> Result<(), CatalogError> {
    let template = rows
        .iter()
        .find(|r| r["bmapId"] == 401 && r["no"] == 3700)
        .cloned()
        .ok_or(CatalogError::Malformed)?;
    let ids: std::collections::HashSet<i64> =
        rows.iter().filter_map(|r| r["kindId"].as_i64()).collect();
    if (3701..=5000).any(|n| ids.contains(&(40000 + n))) {
        return Err(CatalogError::Malformed);
    }
    let lengths: Vec<usize> = ["mobZone1", "mobZone2"]
        .iter()
        .map(|key| {
            template[*key]
                .as_array()
                .map(Vec::len)
                .ok_or(CatalogError::Malformed)
        })
        .collect::<Result<_, _>>()?;
    if lengths[1] == 0 {
        return Err(CatalogError::Malformed);
    }
    for n in 3701..=5000 {
        let mut row = template.clone();
        row["kindId"] = json!(40000 + n);
        row["no"] = json!(n);
        row["coin"] = json!(371900 + 100 * (n - 3700));
        for zone in 1..=2 {
            row[format!("mobZone{zone}")] = json!((1..=lengths[zone - 1])
                .map(|i| 90000000 + n * 100 + zone as i64 * 10 + i as i64)
                .collect::<Vec<_>>());
        }
        row["showMobIds"] = row["mobZone2"].clone();
        row["showBossId"] = row["mobZone2"]
            .as_array()
            .and_then(|v| v.last())
            .cloned()
            .ok_or(CatalogError::Malformed)?;
        rows.push(row);
    }
    Ok(())
}
fn num(row: &Value, key: &str) -> Result<f64, CatalogError> {
    row.get(key)
        .and_then(Value::as_f64)
        .ok_or(CatalogError::Malformed)
}
fn floor_number(n: f64) -> Result<Value, CatalogError> {
    if !n.is_finite() || n.floor() < i64::MIN as f64 || n.floor() >= i64::MAX as f64 {
        return Err(CatalogError::Malformed);
    }
    Ok(json!(n.floor() as i64))
}

/// Mirrors profile.character; callers must use the same role and experience tables.
pub fn character(
    roles: &[Value],
    experience: &[Value],
    kind_id: i64,
    idx: i64,
    star: i64,
) -> Result<Value, CatalogError> {
    let role = roles
        .iter()
        .find(|r| r["kindId"].as_i64() == Some(kind_id))
        .ok_or(CatalogError::MissingRole)?;
    let exp = experience
        .iter()
        .find(|r| r["level"].as_i64() == Some(1))
        .ok_or(CatalogError::Malformed)?;
    let growth = 1.0 + 0.25 * ((star - 1) as f64);
    let mut attrs = Map::new();
    for (key, base, grow) in [
        ("hp", "initHp", "hpGrowth"),
        ("atk", "initAtk", "atkGrowth"),
        ("def", "initDef", "defGrowth"),
        ("mdef", "initMdef", "mdefGrowth"),
    ] {
        attrs.insert(
            key.into(),
            floor_number(num(role, base)? + (num(role, grow)? * growth).floor())?,
        );
    }
    for key in ["hit", "crit", "dodge"] {
        attrs.insert(key.into(), floor_number(num(role, key)?)?);
    }
    for key in ["hpGrowth", "atkGrowth", "defGrowth", "mdefGrowth"] {
        attrs.insert(key.into(), floor_number(num(role, key)? * growth)?);
    }
    let evls = role["initEvlItemIds"]
        .as_array()
        .ok_or(CatalogError::Malformed)?;
    let mut equipment = Map::new();
    for (i, kind) in evls.iter().enumerate() {
        equipment.insert(
            format!("evlItem_{}", i + 1),
            json!({"kindId":kind,"level":1}),
        );
    }
    let skill = role["skillIds"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_i64)
        .ok_or(CatalogError::Malformed)?;
    let mut skills = Map::new();
    skills.insert(skill.to_string(), json!({"kindId":skill,"level":1}));
    let souls: Map<String, Value> = (1..10).map(|i| (i.to_string(), json!(0))).collect();
    let next = exp.get("roleExp").ok_or(CatalogError::Malformed)?;
    Ok(
        json!({"idx":idx,"kindId":kind_id,"level":1,"star":star,"experience":0,"nextLevelExp":next,"attr":attrs,"initAttr":attrs,"skills":skills,"awakeSkills":{},"awakeLevel":0,"awakeRateIncreaseTimes":0,"evolveSkillRateIncreaseTimes":0,"evolveSkillIds":[],"trainLevelMap":{},"trainUnlockMap":{},"soulLevelMap":souls,"skillLevels":{},"equipments":equipment,"power":0}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_names_fail_closed() {
        assert!(matches!(
            table(Path::new("."), "../role"),
            Err(CatalogError::InvalidName)
        ));
    }
    #[test]
    fn endless_extension_builds_1300_unique_floors() {
        let mut rows = vec![
            json!({"kindId":43700,"bmapId":401,"no":3700,"coin":371900,"mobZone1":[1,2],"mobZone2":[3,4],"showMobIds":[3,4],"showBossId":4}),
        ];
        extend_endless(&mut rows).unwrap();
        assert_eq!(rows.len(), 1301);
        assert_eq!(rows[1]["kindId"], 43701);
        assert_eq!(rows[1]["coin"], 372000);
        assert_eq!(rows[1]["mobZone2"], json!([90370121, 90370122]));
        assert_eq!(rows[1300]["no"], 5000);
        assert_eq!(rows[1300]["coin"], 501900);
        assert!(matches!(
            extend_endless(&mut rows),
            Err(CatalogError::Malformed)
        ));
    }
    #[test]
    fn character_includes_equipment_and_all_nine_souls() {
        let r = json!({"kindId":7,"initHp":10.5,"initAtk":2,"initDef":3,"initMdef":4,"hpGrowth":2.5,"atkGrowth":2,"defGrowth":2,"mdefGrowth":2,"hit":100,"crit":0,"dodge":0,"skillIds":[9],"initEvlItemIds":[12,13]});
        let c = character(&[r], &[json!({"level":1,"roleExp":20})], 7, 5, 1).unwrap();
        assert_eq!(c["attr"]["hp"], 12);
        assert_eq!(c["equipments"]["evlItem_2"]["kindId"], 13);
        assert_eq!(c["soulLevelMap"].as_object().unwrap().len(), 9);
    }
}
