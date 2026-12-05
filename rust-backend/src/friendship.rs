//! Unlock owned friendship members atomically and rebuild role attributes.
use crate::{
    catalog, inventory_grant::Entities, progression::ProgressError, role_recalc::Recalculator,
};
use serde_json::{Map, Value};
use std::{collections::HashSet, path::Path};

pub struct Friendships {
    rows: Vec<Value>,
    calc: Recalculator,
}
impl Friendships {
    pub fn load(root: &Path) -> Result<Self, ProgressError> {
        Ok(Self {
            rows: catalog::table(root, "friendship").map_err(|_| ProgressError::Data)?,
            calc: Recalculator::load(root)?,
        })
    }
    pub fn unlock(
        &self,
        entities: &Entities,
        player: &mut Value,
        args: &Map<String, Value>,
    ) -> Result<(), ProgressError> {
        let id = args
            .get("friendShipId")
            .and_then(Value::as_i64)
            .filter(|x| (1..=1_000_000_000).contains(x))
            .ok_or(ProgressError::Data)?;
        let class = args
            .get("classId")
            .and_then(Value::as_i64)
            .filter(|x| (1..=1_000_000_000).contains(x))
            .ok_or(ProgressError::Data)?;
        let row = self
            .rows
            .iter()
            .find(|r| r["kindId"].as_i64() == Some(id))
            .ok_or(ProgressError::Data)?;
        let required = row["requiredClassIds"]
            .as_array()
            .ok_or(ProgressError::Data)?;
        let mut owned = HashSet::new();
        for role in player["team"]["roles"]
            .as_object()
            .ok_or(ProgressError::Data)?
            .values()
        {
            let kind = role["kindId"].as_i64().ok_or(ProgressError::Data)?;
            owned.insert(
                entities.get(kind).map_err(|_| ProgressError::Data)?["classId"]
                    .as_i64()
                    .ok_or(ProgressError::Data)?,
            );
        }
        if !required.iter().any(|v| v.as_i64() == Some(class))
            || !required
                .iter()
                .all(|v| v.as_i64().is_some_and(|c| owned.contains(&c)))
        {
            return Err(ProgressError::Data);
        }
        let mut copy = player.clone();
        let map = copy["friendshipUnlockMap"]
            .as_object_mut()
            .ok_or(ProgressError::Data)?;
        let group = map
            .entry(id.to_string())
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .ok_or(ProgressError::Data)?;
        if group.get(&class.to_string()).is_some_and(|v| v == true) {
            return Err(ProgressError::Data);
        }
        group.insert(class.to_string(), Value::Bool(true));
        self.calc.friendships(entities, &mut copy)?;
        *player = copy;
        Ok(())
    }
}
