//! Restricted integration for ordinary status and numeric buffs across entities.
//! The engine must dispatch timeout events and nontrivial callbacks; unsupported
//! nested/interleaved callbacks are rejected until the complete replay exists.
use crate::{
    combat_activate::ActivationSequence, combat_static_lifecycle::StaticEffects,
    combat_status::StatusEffects,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
#[derive(Debug)]
pub enum BuffBattleError {
    Invalid,
    Unsupported,
    Activation,
    Effect,
}
#[derive(Clone)]
pub struct BuffBattle {
    status: HashMap<i64, StatusEffects>,
    numeric: HashMap<i64, StaticEffects>,
    pub next_id: u64,
}
impl Default for BuffBattle {
    fn default() -> Self {
        Self::new()
    }
}
fn idx(entities: &[Value], id: i64) -> Result<usize, BuffBattleError> {
    entities
        .iter()
        .position(|v| v["entityId"].as_i64() == Some(id))
        .ok_or(BuffBattleError::Invalid)
}
/// Apply status callbacks whose state changes are fully represented here.
fn run_status_actions(
    entities: &mut [Value],
    owner: i64,
    actions: &[Value],
) -> Result<(), BuffBattleError> {
    for action in actions {
        if action[0] == "hpPct"
            && crate::combat_truth::truth(&entities[idx(entities, owner)?]["died"])
        {
            return Err(BuffBattleError::Unsupported);
        }
        if action[0] == "interruptSkill" {
            let i = idx(entities, owner)?;
            if crate::combat_truth::truth(&entities[i]["invincible"])
                || crate::combat_truth::truth(&entities[i]["unAction"])
            {
                continue;
            }
            if crate::combat_truth::truth(&entities[i]["buffs"]["singBuff"]) {
                return Err(BuffBattleError::Unsupported);
            }
            let skill_id = entities[i]["curSkillId"]
                .as_i64()
                .ok_or(BuffBattleError::Invalid)?
                .to_string();
            let skill = entities[i]["fightSkills"]
                .get_mut(&skill_id)
                .ok_or(BuffBattleError::Invalid)?;
            if !crate::combat_truth::truth(&skill["isShaking"]) {
                continue;
            }
            let time = skill["data"]["shakeTime"]
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or(BuffBattleError::Invalid)?;
            if crate::combat_truth::truth(&skill["data"]["isInterruptUnReset"]) {
                skill["coolDownTime"] = json!(3);
            }
            skill["shakeTime"] = json!(time);
            skill["shakeDownTime"] = json!(time);
            skill["isShaking"] = json!(false);
        }
        if action[0] == "setTargetNearest" {
            let i = idx(entities, owner)?;
            let origin = entities[i].clone();
            let team = if origin["teamId"] == 1 { 2 } else { 1 };
            let team = if crate::combat_truth::truth(&origin["confused"]) {
                if team == 1 {
                    2
                } else {
                    1
                }
            } else {
                team
            };
            let mut by_id = serde_json::Map::new();
            for entity in entities.iter() {
                let id = entity["entityId"]
                    .as_i64()
                    .ok_or(BuffBattleError::Invalid)?;
                by_id.insert(id.to_string(), entity.clone());
            }
            let mut skipped = serde_json::Map::new();
            skipped.insert(owner.to_string(), json!(true));
            let selected = crate::combat_target::distance_estimate(
                &Value::Object(by_id),
                &json!(team),
                &origin,
                &Value::Object(skipped),
                "min",
            )
            .map_err(|_| BuffBattleError::Effect)?;
            entities[i]["targetId"] = selected.map_or(Value::Null, |e| e["entityId"].clone());
        }
    }
    Ok(())
}
fn contains(snapshot: Option<Value>, effect: &Value) -> bool {
    snapshot
        .and_then(|v| v.as_array().cloned())
        .is_some_and(|a| a.iter().any(|v| v["effect"] == *effect))
}
impl BuffBattle {
    pub const AUTO_CLEAR_EFFECTS: [&'static str; 6] = [
        "damageInterrupted",
        "dizziness",
        "dizziness_1",
        "unAction",
        "drag",
        "terror",
    ];
    pub fn new() -> Self {
        Self {
            status: HashMap::new(),
            numeric: HashMap::new(),
            next_id: 1,
        }
    }
    /// Execute ordinary buffs in order, returning scheduler commands tagged with
    /// entity and effect family. Rejects actions needing immediate engine callbacks.
    pub fn activate(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffBattleError> {
        let mut seen = HashSet::new();
        for e in entities.iter() {
            let id = e["entityId"].as_i64().ok_or(BuffBattleError::Invalid)?;
            if !seen.insert(id) {
                return Err(BuffBattleError::Invalid);
            }
        }
        if defs.iter().any(|d| {
            !matches!(d["type"].as_i64(), Some(1 | 2))
                || crate::combat_truth::truth(&d["extra"]["useActivateIds"])
                || crate::combat_truth::truth(&d["extra"]["clearActivateIds"])
        }) {
            return Err(BuffBattleError::Unsupported);
        }
        let ti = idx(entities, target)?;
        let ai = idx(entities, attacker)?;
        let mut copy = entities.clone();
        let mut state = self.clone();
        let mut sequence = ActivationSequence::new(
            copy[ti].clone(),
            copy[ai].clone(),
            defs,
            skill,
            level,
            state.next_id,
        )
        .map_err(|_| BuffBattleError::Activation)?;
        let mut events = Vec::new();
        let mut used = 0;
        while !sequence.is_done() {
            let roll = if sequence
                .needs_roll()
                .map_err(|_| BuffBattleError::Activation)?
            {
                let n = *rolls.get(used).ok_or(BuffBattleError::Invalid)?;
                used += 1;
                Some(n)
            } else {
                None
            };
            if let Some(cmd) = sequence
                .step(roll)
                .map_err(|_| BuffBattleError::Activation)?
            {
                let owner = cmd[2].as_i64().ok_or(BuffBattleError::Invalid)?;
                let id = cmd[1].as_u64().ok_or(BuffBattleError::Invalid)?;
                let kind = cmd[4]["type"].as_i64().ok_or(BuffBattleError::Invalid)?;
                let i = idx(&copy, owner)?;
                let mut actions = Vec::new();
                if kind == 1 {
                    if contains(
                        state.numeric.get(&owner).map(StaticEffects::snapshot),
                        &cmd[4]["effect"],
                    ) {
                        return Err(BuffBattleError::Unsupported);
                    }
                    let original = copy[i].get("curSkillUninterrupt").cloned();
                    let use_skill_map = cmd[4]["extra"]["status"] == "silence"
                        && copy[i]["fightSkills"].is_object();
                    if use_skill_map {
                        let key = copy[i]["curSkillId"].as_i64().unwrap_or(0).to_string();
                        let skill = copy[i]["fightSkills"].get(&key);
                        let blocked = skill.is_none_or(|v| {
                            crate::combat_truth::truth(&v["data"]["isUnInterrupt"])
                        });
                        copy[i]["curSkillUninterrupt"] = json!(blocked);
                    }
                    state
                        .status
                        .entry(owner)
                        .or_default()
                        .apply_assigned(&mut copy[i], &cmd[4], id, &mut actions)
                        .map_err(|_| BuffBattleError::Effect)?;
                    if use_skill_map {
                        if let Some(value) = original {
                            copy[i]["curSkillUninterrupt"] = value;
                        } else if let Some(map) = copy[i].as_object_mut() {
                            map.shift_remove("curSkillUninterrupt");
                        }
                    }
                    if actions.iter().any(|a| a[0] == "interruptSkill")
                        && (contains(
                            state.status.get(&owner).map(StatusEffects::snapshot),
                            &json!("singBuff"),
                        ) || contains(
                            state.numeric.get(&owner).map(StaticEffects::snapshot),
                            &json!("singBuff"),
                        ))
                    {
                        return Err(BuffBattleError::Unsupported);
                    }
                } else {
                    if contains(
                        state.status.get(&owner).map(StatusEffects::snapshot),
                        &cmd[4]["effect"],
                    ) {
                        return Err(BuffBattleError::Unsupported);
                    }
                    let source = copy[idx(&copy, attacker)?].clone();
                    actions = state
                        .numeric
                        .entry(owner)
                        .or_default()
                        .apply(&mut copy[i], &source, &cmd[4], id)
                        .map_err(|_| BuffBattleError::Effect)?;
                }
                if actions.iter().any(|a| {
                    a[0] != "setTimeout"
                        && a[0] != "clearTimeout"
                        && a[0] != "setMp"
                        && a[0] != "setTargetNearest"
                        && a[0] != "setCurSkill"
                        && a[0] != "interruptSkill"
                        && a[0] != "hpPct"
                }) {
                    return Err(BuffBattleError::Unsupported);
                }
                run_status_actions(&mut copy, owner, &actions)?;
                for action in actions {
                    events.push(json!([owner, kind, id, action]));
                }
            }
        }
        let result = sequence.finish().map_err(|_| BuffBattleError::Activation)?;
        state.next_id = result["nextId"].as_u64().ok_or(BuffBattleError::Invalid)?;
        *self = state;
        *entities = copy;
        Ok(
            json!({"recipient":result["recipient"],"buffInfos":result["buffInfos"],"events":events,"rollsUsed":used}),
        )
    }
    pub fn expire(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        kind: i64,
        id: u64,
    ) -> Result<Vec<Value>, BuffBattleError> {
        let i = idx(entities, owner)?;
        let mut copy = entities.clone();
        let mut state = self.clone();
        let mut actions = Vec::new();
        match kind {
            1 => state
                .status
                .get_mut(&owner)
                .ok_or(BuffBattleError::Invalid)?
                .expire(&mut copy[i], id, &mut actions)
                .map_err(|_| BuffBattleError::Effect)?,
            2 => {
                actions = state
                    .numeric
                    .get_mut(&owner)
                    .ok_or(BuffBattleError::Invalid)?
                    .expire(&mut copy[i], id)
                    .map_err(|_| BuffBattleError::Effect)?
            }
            _ => return Err(BuffBattleError::Invalid),
        }
        if actions.iter().any(|a| {
            a[0] != "setTimeout"
                && a[0] != "clearTimeout"
                && a[0] != "setTargetNearest"
                && a[0] != "setCurSkill"
                && a[0] != "hpPct"
        }) {
            return Err(BuffBattleError::Unsupported);
        }
        run_status_actions(&mut copy, owner, &actions)?;
        *self = state;
        *entities = copy;
        Ok(actions)
    }
    /// Active effects for an owner, in battle-wide creation order.
    pub fn snapshot(&self, owner: i64) -> Vec<Value> {
        let mut entries = Vec::new();
        for (kind, snapshot) in [
            (1, self.status.get(&owner).map(StatusEffects::snapshot)),
            (2, self.numeric.get(&owner).map(StaticEffects::snapshot)),
        ] {
            if let Some(snapshot) = snapshot {
                if let Some(items) = snapshot.as_array() {
                    for item in items {
                        entries.push(json!({"id":item["id"],"kind":kind,"effect":item["effect"]}));
                    }
                }
            }
        }
        entries.sort_by_key(|entry| entry["id"].as_u64().unwrap_or(0));
        entries
    }
    pub fn has_matching(
        &self,
        owner: i64,
        field: &str,
        value: &Value,
    ) -> Result<bool, BuffBattleError> {
        let status = match self.status.get(&owner) {
            Some(e) => !e
                .find_by(field, value)
                .map_err(|_| BuffBattleError::Effect)?
                .is_empty(),
            None => false,
        };
        let numeric = match self.numeric.get(&owner) {
            Some(e) => !e
                .find_by(field, value)
                .map_err(|_| BuffBattleError::Effect)?
                .is_empty(),
            None => false,
        };
        Ok(status || numeric)
    }
    pub fn matching(
        &self,
        owner: i64,
        field: &str,
        value: &Value,
    ) -> Result<Vec<(u64, i64, String)>, BuffBattleError> {
        let snapshot = self.snapshot(owner);
        let mut result = Vec::new();
        for (kind, ids) in [
            (
                1,
                match self.status.get(&owner) {
                    Some(e) => e
                        .find_by(field, value)
                        .map_err(|_| BuffBattleError::Effect)?,
                    None => Vec::new(),
                },
            ),
            (
                2,
                match self.numeric.get(&owner) {
                    Some(e) => e
                        .find_by(field, value)
                        .map_err(|_| BuffBattleError::Effect)?,
                    None => Vec::new(),
                },
            ),
        ] {
            for id in ids {
                let item = snapshot
                    .iter()
                    .find(|e| e["id"].as_u64() == Some(id) && e["kind"] == kind)
                    .ok_or(BuffBattleError::Invalid)?;
                result.push((
                    id,
                    kind,
                    item["effect"]
                        .as_str()
                        .ok_or(BuffBattleError::Invalid)?
                        .to_owned(),
                ));
            }
        }
        Ok(result)
    }
    pub fn clear_exact(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        kind: i64,
        id: u64,
    ) -> Result<Vec<Value>, BuffBattleError> {
        let i = idx(entities, owner)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut actions = Vec::new();
        match kind {
            1 => state
                .status
                .get_mut(&owner)
                .ok_or(BuffBattleError::Invalid)?
                .clear(&mut copy[i], id, &mut actions)
                .map_err(|_| BuffBattleError::Effect)?,
            2 => {
                actions = state
                    .numeric
                    .get_mut(&owner)
                    .ok_or(BuffBattleError::Invalid)?
                    .clear(&mut copy[i], id)
                    .map_err(|_| BuffBattleError::Effect)?
            }
            _ => return Err(BuffBattleError::Invalid),
        }
        if actions.iter().any(|a| {
            a[0] != "clearTimeout"
                && a[0] != "setTargetNearest"
                && a[0] != "setCurSkill"
                && a[0] != "hpPct"
        }) {
            return Err(BuffBattleError::Unsupported);
        }
        run_status_actions(&mut copy, owner, &actions)?;
        *self = state;
        *entities = copy;
        Ok(actions
            .into_iter()
            .map(|action| json!([owner, kind, id, action]))
            .collect())
    }
    /// Clear one live query in game order for one supported effect family.
    /// Mixed families require the future shared effect-group dispatcher.
    pub fn clear_query(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        field: &str,
        value: &Value,
    ) -> Result<Vec<Value>, BuffBattleError> {
        let i = idx(entities, owner)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let status_ids = match state.status.get(&owner) {
            Some(e) => e
                .find_by(field, value)
                .map_err(|_| BuffBattleError::Effect)?,
            None => Vec::new(),
        };
        let numeric_ids = match state.numeric.get(&owner) {
            Some(e) => e
                .find_by(field, value)
                .map_err(|_| BuffBattleError::Effect)?,
            None => Vec::new(),
        };
        if !status_ids.is_empty() && !numeric_ids.is_empty() {
            return Err(BuffBattleError::Unsupported);
        }
        let mut events = Vec::new();
        for (kind, ids) in [(1, status_ids), (2, numeric_ids)] {
            for id in ids {
                let mut actions = Vec::new();
                if kind == 1 {
                    state
                        .status
                        .get_mut(&owner)
                        .ok_or(BuffBattleError::Invalid)?
                        .clear(&mut copy[i], id, &mut actions)
                        .map_err(|_| BuffBattleError::Effect)?;
                } else {
                    actions = state
                        .numeric
                        .get_mut(&owner)
                        .ok_or(BuffBattleError::Invalid)?
                        .clear(&mut copy[i], id)
                        .map_err(|_| BuffBattleError::Effect)?;
                }
                for action in actions {
                    if action[0] != "clearTimeout" {
                        return Err(BuffBattleError::Unsupported);
                    }
                    events.push(json!([owner, kind, id, action]));
                }
            }
        }
        *self = state;
        *entities = copy;
        Ok(events)
    }
    /// Clear supported control groups and return timer cancellations. Other
    /// effect families or side-effect callbacks must be handled by the full engine.
    pub fn clear_auto_control(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
    ) -> Result<Vec<Value>, BuffBattleError> {
        let i = idx(entities, owner)?;
        if self.numeric.get(&owner).is_some_and(|effects| {
            Self::AUTO_CLEAR_EFFECTS
                .iter()
                .any(|name| contains(Some(effects.snapshot()), &json!(name)))
        }) {
            return Err(BuffBattleError::Unsupported);
        }
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut events = Vec::new();
        if let Some(effects) = state.status.get_mut(&owner) {
            for name in Self::AUTO_CLEAR_EFFECTS {
                let mut actions = Vec::new();
                effects
                    .clear_group(&mut copy[i], name, &mut actions)
                    .map_err(|_| BuffBattleError::Effect)?;
                for action in actions {
                    if action[0] != "clearTimeout" {
                        return Err(BuffBattleError::Unsupported);
                    }
                    events.push(json!([owner, 1, action]));
                }
            }
        }
        *self = state;
        *entities = copy;
        Ok(events)
    }
    /// Clear one status group, rejecting other effect families and callbacks
    /// requiring target selection or movement from the full battle engine.
    pub fn clear_status_group(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        name: &str,
    ) -> Result<Vec<Value>, BuffBattleError> {
        let i = idx(entities, owner)?;
        if self
            .numeric
            .get(&owner)
            .is_some_and(|e| contains(Some(e.snapshot()), &json!(name)))
        {
            return Err(BuffBattleError::Unsupported);
        }
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut out = Vec::new();
        if let Some(e) = state.status.get_mut(&owner) {
            let mut actions = Vec::new();
            e.clear_group(&mut copy[i], name, &mut actions)
                .map_err(|_| BuffBattleError::Effect)?;
            for action in actions {
                if action[0] != "clearTimeout"
                    && action[0] != "setCurSkill"
                    && action[0] != "setTargetNearest"
                {
                    return Err(BuffBattleError::Unsupported);
                }
                out.push(json!([owner, 1, 0, action]));
            }
        }
        let callbacks: Vec<Value> = out.iter().map(|event| event[3].clone()).collect();
        run_status_actions(&mut copy, owner, &callbacks)?;
        *self = state;
        *entities = copy;
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status() -> Value {
        json!({"type":1,"kindId":1,"effect":"dizziness","isAttacker":0,"timeout":2,"overlapTimes":1,"extra":{"status":"dizziness"}})
    }
    fn buff() -> Value {
        json!({"type":2,"kindId":2,"effect":"attackBuff","isAttacker":0,"timeout":2,"overlapTimes":1,"extra":{"symbol":"+","growth":0,"atk":10}})
    }
    #[test]
    fn applies_and_expires_mixed_buff_types() {
        let mut b = BuffBattle::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        let r = b
            .activate(
                &mut c,
                1,
                2,
                vec![status(), buff()],
                json!({}),
                json!(1),
                &[],
            )
            .unwrap();
        assert_eq!(c[0]["atk"], 110.0);
        assert_eq!(c[0]["dizziness"], true);
        assert_eq!(r["events"][0][1], 1);
        assert_eq!(r["events"][1][1], 2);
        b.expire(&mut c, 1, 2, 2).unwrap();
        assert_eq!(c[0]["atk"], 100.0);
        b.expire(&mut c, 1, 1, 1).unwrap();
        assert_eq!(c[0]["dizziness"], false);
    }
    #[test]
    fn hp_change_notifies_and_dead_entity_fails_atomically() {
        let mut b = BuffBattle::new();
        let mut hp_buff = buff();
        hp_buff["effect"] = json!("hpBuff");
        hp_buff["extra"] = json!({"symbol":"+", "growth":0, "hp":100});
        let mut c = vec![
            json!({"entityId":1,"hp":500,"maxHp":1000,"hpPct":50,"died":false}),
            json!({"entityId":2}),
        ];
        let result = b
            .activate(
                &mut c,
                1,
                2,
                vec![hp_buff.clone()],
                json!({}),
                json!(1),
                &[],
            )
            .unwrap();
        assert_eq!(c[0]["hpPct"], 60.0);
        assert!(result["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e[3][0] == "hpPct"));
        let events = b.expire(&mut c, 1, 2, 1).unwrap();
        assert_eq!(c[0]["hpPct"], 50.0);
        assert!(events.iter().any(|e| e[0] == "hpPct"));
        c[0]["died"] = json!(true);
        let before = c.clone();
        assert!(b
            .activate(&mut c, 1, 2, vec![hp_buff], json!({}), json!(1), &[])
            .is_err());
        assert_eq!(c, before);
    }
    #[test]
    fn mixed_effect_groups_and_callbacks_fail_without_partial_mutation() {
        let mut b = BuffBattle::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        let before = c.clone();
        let mut same = buff();
        same["effect"] = json!("dizziness");
        assert!(b
            .activate(&mut c, 1, 2, vec![status(), same], json!({}), json!(1), &[])
            .is_err());
        assert_eq!(c, before);
        assert_eq!(b.next_id, 1);
    }
}
