//! Restricted scheduler integration for status and numeric buffs. It is not a
//! full battle replay and rejects callbacks that need other combat subsystems.
use crate::{
    combat_activate::ActivationSequence,
    combat_buff_battle::BuffBattle,
    combat_periodic_energy::PeriodicEnergy,
    combat_scheduler::{CombatScheduler, SchedulerError},
};
use serde_json::{json, Value};
use std::collections::HashMap;
#[derive(Debug)]
pub enum BuffRuntimeError {
    Invalid,
    Battle,
    Timer,
    Unsupported,
}
#[derive(Clone)]
enum Callback {
    Normal(i64, i64, u64, u64),
    Delay(u64),
    Periodic(u64),
    Expire(u64),
    SpecialExpire(u64),
}
#[derive(Clone)]
struct PeriodicEntry {
    owner: i64,
    name: String,
    data: Value,
    effect: PeriodicEnergy,
}
#[derive(Clone)]
struct SpecialEntry {
    owner: i64,
    name: String,
    data: Value,
    expiry: Option<u64>,
}
fn sync_group(
    groups: &mut HashMap<i64, Vec<String>>,
    battle: &BuffBattle,
    periodic: &HashMap<u64, PeriodicEntry>,
    special: &HashMap<u64, SpecialEntry>,
    owner: i64,
    name: &str,
) {
    if !special.values().any(|p| p.owner == owner && p.name == name)
        && !periodic
            .values()
            .any(|p| p.owner == owner && p.name == name)
        && !battle.snapshot(owner).iter().any(|v| v["effect"] == name)
    {
        if let Some(order) = groups.get_mut(&owner) {
            order.retain(|v| v != name);
        }
    }
}
#[derive(Clone, Default)]
pub struct BuffRuntime {
    pub battle: BuffBattle,
    auto: bool,
    scheduler: CombatScheduler,
    local: HashMap<(i64, i64, u64), u64>,
    callbacks: HashMap<u64, Callback>,
    periodic: HashMap<u64, PeriodicEntry>,
    special: HashMap<u64, SpecialEntry>,
    groups: HashMap<i64, Vec<String>>,
}
impl BuffRuntime {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_auto(&mut self, enabled: bool) {
        self.auto = enabled;
    }
    fn group_exists(&self, owner: i64, name: &str) -> bool {
        self.special
            .values()
            .any(|p| p.owner == owner && p.name == name)
            || self
                .periodic
                .values()
                .any(|p| p.owner == owner && p.name == name)
            || self
                .battle
                .snapshot(owner)
                .iter()
                .any(|b| b["effect"] == name)
    }
    fn drop_empty_group(&mut self, owner: i64, name: &str) {
        if !self.group_exists(owner, name) {
            if let Some(groups) = self.groups.get_mut(&owner) {
                groups.retain(|v| v != name);
            }
        }
    }
    fn append_group(&mut self, owner: i64, name: &str) {
        let groups = self.groups.entry(owner).or_default();
        if !groups.iter().any(|v| v == name) {
            groups.push(name.to_owned());
        }
    }
    /// Execute removeBuff's callback for supported active effect families.
    /// The caller owns the special buff's own lifecycle and ID.
    pub fn remove_effect_callback(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        data: &Value,
    ) -> Result<Vec<Value>, BuffRuntimeError> {
        let mut seq = crate::combat_remove_effect::RemovalSequence::new(data)
            .map_err(|_| BuffRuntimeError::Unsupported)?;
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut events = Vec::new();
        while let Some(query) = seq.next_query() {
            let field = query[0].as_str().ok_or(BuffRuntimeError::Invalid)?;
            let mut matches = state
                .battle
                .matching(owner, field, &query[1])
                .map_err(|_| BuffRuntimeError::Battle)?;
            matches.extend(state.periodic.iter().filter_map(|(id, p)| {
                if p.owner == owner && crate::combat_truth::loose_equal(&p.data[field], &query[1]) {
                    Some((*id, 3, p.name.clone()))
                } else {
                    None
                }
            }));
            matches.extend(state.special.iter().filter_map(|(id, p)| {
                if p.owner == owner && crate::combat_truth::loose_equal(&p.data[field], &query[1]) {
                    Some((*id, 4, p.name.clone()))
                } else {
                    None
                }
            }));
            let order = state.groups.get(&owner).cloned().unwrap_or_default();
            if matches.iter().any(|(_, _, name)| !order.contains(name)) {
                return Err(BuffRuntimeError::Invalid);
            }
            matches
                .sort_by_key(|(id, _, name)| (order.iter().position(|v| v == name).unwrap(), *id));
            for (id, kind, name) in matches {
                if kind == 3 {
                    if state
                        .callbacks
                        .values()
                        .any(|cb| matches!(cb,Callback::Expire(v) if *v==id))
                    {
                        let timers: Vec<u64> = state
                            .callbacks
                            .iter()
                            .filter_map(|(timer, cb)| match cb {
                                Callback::Delay(v)
                                | Callback::Periodic(v)
                                | Callback::Expire(v)
                                    if *v == id =>
                                {
                                    Some(*timer)
                                }
                                _ => None,
                            })
                            .collect();
                        for timer in timers {
                            state.scheduler.cancel(timer);
                            state.callbacks.remove(&timer);
                        }
                        state.periodic.remove(&id);
                    }
                } else if kind == 4 {
                    state.clear_special(&mut copy, id)?;
                } else {
                    let actions = state
                        .battle
                        .clear_exact(&mut copy, owner, kind, id)
                        .map_err(|_| BuffRuntimeError::Battle)?;
                    state.consume(&json!(actions))?;
                    events.extend(actions);
                }
                state.drop_empty_group(owner, &name);
            }
        }
        *self = state;
        *entities = copy;
        Ok(events)
    }
    /// Resolve game-table IDs before applying the mixed activation batch.
    pub fn activate_catalog(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        entries: &[Value],
        catalog: &crate::combat_activate::BuffCatalog<'_>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffRuntimeError> {
        let definitions = catalog
            .resolve(entries)
            .map_err(|_| BuffRuntimeError::Invalid)?;
        self.activate_mixed(entities, target, attacker, definitions, skill, level, rolls)
    }
    /// Activate status, numeric and periodic-energy effects in original order.
    /// The entire batch is rolled back if an unsupported callback is encountered.
    pub fn activate_mixed(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffRuntimeError> {
        if entities
            .iter()
            .filter(|e| e["entityId"].as_i64() == Some(target))
            .count()
            != 1
            || entities
                .iter()
                .filter(|e| e["entityId"].as_i64() == Some(attacker))
                .count()
                != 1
        {
            return Err(BuffRuntimeError::Invalid);
        }
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut recipient = target;
        let mut used = 0usize;
        let mut groups = serde_json::Map::new();
        let mut events = Vec::new();
        for definition in defs {
            let result = if definition["type"] == 3 || definition["type"] == 4 {
                let target_entity = copy
                    .iter()
                    .find(|e| e["entityId"].as_i64() == Some(recipient))
                    .ok_or(BuffRuntimeError::Invalid)?
                    .clone();
                let attacker_entity = copy
                    .iter()
                    .find(|e| e["entityId"].as_i64() == Some(attacker))
                    .ok_or(BuffRuntimeError::Invalid)?
                    .clone();
                let mut sequence = ActivationSequence::new(
                    target_entity,
                    attacker_entity,
                    vec![definition],
                    skill.clone(),
                    level.clone(),
                    state.battle.next_id,
                )
                .map_err(|_| BuffRuntimeError::Battle)?;
                let roll = if sequence
                    .needs_roll()
                    .map_err(|_| BuffRuntimeError::Battle)?
                {
                    let r = *rolls.get(used).ok_or(BuffRuntimeError::Invalid)?;
                    used += 1;
                    Some(r)
                } else {
                    None
                };
                let command = sequence.step(roll).map_err(|_| BuffRuntimeError::Battle)?;
                let output = sequence.finish().map_err(|_| BuffRuntimeError::Battle)?;
                if let Some(command) = command {
                    let owner = command[2].as_i64().ok_or(BuffRuntimeError::Invalid)?;
                    let id = if command[4]["type"] == 3 {
                        state.add_periodic(&copy, owner, attacker, command[4].clone())?
                    } else {
                        let (id, actions) =
                            state.add_special(&mut copy, owner, command[4].clone())?;
                        events.extend(actions);
                        id
                    };
                    if command[1].as_u64() != Some(id) {
                        return Err(BuffRuntimeError::Invalid);
                    }
                } else {
                    state.battle.next_id =
                        output["nextId"].as_u64().ok_or(BuffRuntimeError::Invalid)?;
                }
                output
            } else {
                let output = state.activate_one(
                    &mut copy,
                    recipient,
                    attacker,
                    vec![definition],
                    skill.clone(),
                    level.clone(),
                    &rolls[used..],
                )?;
                used += output["rollsUsed"]
                    .as_u64()
                    .ok_or(BuffRuntimeError::Invalid)? as usize;
                events.extend(
                    output["events"]
                        .as_array()
                        .ok_or(BuffRuntimeError::Invalid)?
                        .iter()
                        .cloned(),
                );
                output
            };
            recipient = result["recipient"]
                .as_i64()
                .ok_or(BuffRuntimeError::Invalid)?;
            for (key, value) in result["buffInfos"]
                .as_object()
                .ok_or(BuffRuntimeError::Invalid)?
            {
                groups
                    .entry(key.clone())
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .ok_or(BuffRuntimeError::Invalid)?
                    .extend(
                        value
                            .as_array()
                            .ok_or(BuffRuntimeError::Invalid)?
                            .iter()
                            .cloned(),
                    );
            }
        }
        *self = state;
        *entities = copy;
        Ok(json!({"recipient":recipient,"buffInfos":groups,"events":events,"rollsUsed":used}))
    }
    fn consume(&mut self, events: &Value) -> Result<(), BuffRuntimeError> {
        for e in events.as_array().ok_or(BuffRuntimeError::Invalid)? {
            let owner = e[0].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let kind = e[1].as_i64().ok_or(BuffRuntimeError::Invalid)?;
            let buff = e[2].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            let action = &e[3];
            // Presentation-only MP notification remains in the returned events.
            if action[0] == "setMp"
                || action[0] == "setCurSkill"
                || action[0] == "setTargetNearest"
                || action[0] == "interruptSkill"
                || action[0] == "hpPct"
            {
                continue;
            }
            let local = action[1].as_u64().ok_or(BuffRuntimeError::Invalid)?;
            let key = (owner, kind, local);
            match action[0].as_str() {
                Some("setTimeout") => {
                    let ms = action[2].as_f64().ok_or(BuffRuntimeError::Invalid)?;
                    if self.local.contains_key(&key) {
                        return Err(BuffRuntimeError::Invalid);
                    }
                    let id = self
                        .scheduler
                        .schedule(ms / 1000.0, false)
                        .map_err(|_| BuffRuntimeError::Timer)?;
                    self.local.insert(key, id);
                    self.callbacks
                        .insert(id, Callback::Normal(owner, kind, local, buff));
                }
                Some("clearTimeout") => {
                    if let Some(id) = self.local.remove(&key) {
                        self.scheduler.cancel(id);
                        self.callbacks.remove(&id);
                    }
                }
                _ => return Err(BuffRuntimeError::Invalid),
            }
        }
        Ok(())
    }
    pub fn activate(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffRuntimeError> {
        if defs
            .iter()
            .any(|d| !matches!(d["type"].as_i64(), Some(1 | 2)))
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        self.activate_mixed(entities, target, attacker, defs, skill, level, rolls)
    }
    fn activate_one(
        &mut self,
        entities: &mut Vec<Value>,
        target: i64,
        attacker: i64,
        defs: Vec<Value>,
        skill: Value,
        level: Value,
        rolls: &[f64],
    ) -> Result<Value, BuffRuntimeError> {
        if defs.iter().any(|d| d["extra"]["status"] == "silence")
            && (self.periodic.values().any(|p| p.name == "singBuff")
                || self.special.values().any(|p| p.name == "singBuff"))
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        if defs.len() != 1 {
            return Err(BuffRuntimeError::Invalid);
        }
        if defs.iter().any(|d| {
            self.periodic.values().any(|p| d["effect"] == p.name)
                || self.special.values().any(|p| d["effect"] == p.name)
        }) {
            return Err(BuffRuntimeError::Unsupported);
        }
        let name = defs[0]["effect"]
            .as_str()
            .ok_or(BuffRuntimeError::Invalid)?
            .to_owned();
        let mut state = self.clone();
        let mut copy = entities.clone();
        let previous = state.battle.clone();
        let result = state
            .battle
            .activate(&mut copy, target, attacker, defs, skill, level, rolls)
            .map_err(|_| BuffRuntimeError::Battle)?;
        state.consume(&result["events"])?;
        let owner = result["recipient"]
            .as_i64()
            .ok_or(BuffRuntimeError::Invalid)?;
        let added = result["buffInfos"].as_object().is_some_and(|groups| {
            groups
                .values()
                .any(|v| v.as_array().is_some_and(|a| !a.is_empty()))
        });
        if added {
            let before = previous
                .snapshot(owner)
                .iter()
                .filter(|v| v["effect"] == name)
                .count();
            let replaced = before == 1
                && result["events"].as_array().is_some_and(|events| {
                    events
                        .iter()
                        .any(|e| e[0] == owner && e[3][0] == "clearTimeout")
                });
            if replaced {
                if let Some(groups) = state.groups.get_mut(&owner) {
                    groups.retain(|v| v != &name);
                }
            }
            state.append_group(owner, &name);
        }
        *self = state;
        *entities = copy;
        Ok(result)
    }
    fn clear_special(
        &mut self,
        entities: &mut Vec<Value>,
        id: u64,
    ) -> Result<(), BuffRuntimeError> {
        let entry = match self.special.get(&id).cloned() {
            Some(e) => e,
            None => return Ok(()),
        };
        let Some(timer) = entry.expiry else {
            return Ok(());
        };
        let index = entities
            .iter()
            .position(|e| e["entityId"].as_i64() == Some(entry.owner))
            .ok_or(BuffRuntimeError::Invalid)?;
        let key = match entry.name.as_str() {
            "unDizziness" => "unDizzinessRate",
            "unSilence" => "unSilenceRate",
            "unConfused" => "unConfusedRate",
            _ => return Err(BuffRuntimeError::Unsupported),
        };
        let value = entities[index][key]
            .as_f64()
            .ok_or(BuffRuntimeError::Invalid)?;
        entities[index][key] = json!(value - 1.0);
        self.scheduler.cancel(timer);
        self.callbacks.remove(&timer);
        self.special.remove(&id);
        self.drop_empty_group(entry.owner, &entry.name);
        Ok(())
    }
    fn add_special(
        &mut self,
        entities: &mut Vec<Value>,
        owner: i64,
        data: Value,
    ) -> Result<(u64, Vec<Value>), BuffRuntimeError> {
        let name = data["effect"]
            .as_str()
            .ok_or(BuffRuntimeError::Invalid)?
            .to_owned();
        if data["type"] != 4
            || !matches!(
                name.as_str(),
                "removeBuff" | "unDizziness" | "unSilence" | "unConfused"
            )
            || crate::combat_truth::truth(&data["extra"]["useActivateIds"])
            || crate::combat_truth::truth(&data["extra"]["clearActivateIds"])
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        let timeout = data["timeout"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or(BuffRuntimeError::Invalid)?;
        if name == "removeBuff" && timeout > 0.0 {
            return Err(BuffRuntimeError::Unsupported);
        }
        let overlap = data["overlapTimes"]
            .as_u64()
            .ok_or(BuffRuntimeError::Invalid)? as usize;
        if entities
            .iter()
            .filter(|e| e["entityId"].as_i64() == Some(owner))
            .count()
            != 1
        {
            return Err(BuffRuntimeError::Invalid);
        }
        if self
            .periodic
            .values()
            .any(|p| p.owner == owner && p.name == name)
            || self
                .battle
                .snapshot(owner)
                .iter()
                .any(|v| v["effect"] == name)
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut matching: Vec<u64> = state
            .special
            .iter()
            .filter_map(|(id, p)| {
                if p.owner == owner && p.name == name {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        matching.sort_unstable();
        if matching.len() > overlap {
            state.clear_special(&mut copy, matching[0])?;
        }
        let id = state.battle.next_id;
        state.battle.next_id = id.checked_add(1).ok_or(BuffRuntimeError::Invalid)?;
        state.append_group(owner, &name);
        state.special.insert(
            id,
            SpecialEntry {
                owner,
                name: name.clone(),
                data: data.clone(),
                expiry: None,
            },
        );
        let events = if name == "removeBuff" {
            state.remove_effect_callback(&mut copy, owner, &data)?
        } else {
            let (key, control) = match name.as_str() {
                "unDizziness" => ("unDizzinessRate", "dizziness"),
                "unSilence" => ("unSilenceRate", "silence"),
                _ => ("unConfusedRate", "confused"),
            };
            if state
                .periodic
                .values()
                .any(|p| p.owner == owner && p.name == control)
                || state
                    .special
                    .values()
                    .any(|p| p.owner == owner && p.name == control)
            {
                return Err(BuffRuntimeError::Unsupported);
            }
            let index = copy
                .iter()
                .position(|e| e["entityId"].as_i64() == Some(owner))
                .ok_or(BuffRuntimeError::Invalid)?;
            let value = copy[index][key].as_f64().ok_or(BuffRuntimeError::Invalid)?;
            copy[index][key] = json!(value + 1.0);
            let actions = state
                .battle
                .clear_status_group(&mut copy, owner, control)
                .map_err(|_| BuffRuntimeError::Battle)?;
            state.consume(&json!(actions))?;
            state.drop_empty_group(owner, control);
            actions
        };
        if timeout > 0.0 {
            let timer = state
                .scheduler
                .schedule(timeout, false)
                .map_err(|_| BuffRuntimeError::Timer)?;
            state.callbacks.insert(timer, Callback::SpecialExpire(id));
            state
                .special
                .get_mut(&id)
                .ok_or(BuffRuntimeError::Invalid)?
                .expiry = Some(timer);
        }
        *self = state;
        *entities = copy;
        Ok((id, events))
    }
    /// Add a periodic energy buff, respecting same-type overlap and permanent
    /// effects. Cross-type effect groups remain unsupported.
    pub fn add_periodic(
        &mut self,
        entities: &[Value],
        owner: i64,
        attacker: i64,
        data: Value,
    ) -> Result<u64, BuffRuntimeError> {
        if data["type"] != 3
            || crate::combat_truth::truth(&data["extra"]["useActivateIds"])
            || crate::combat_truth::truth(&data["extra"]["clearActivateIds"])
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        let name = data["effect"]
            .as_str()
            .ok_or(BuffRuntimeError::Invalid)?
            .to_owned();
        if self
            .special
            .values()
            .any(|p| p.owner == owner && p.name == name)
            || self
                .battle
                .snapshot(owner)
                .iter()
                .any(|e| e["effect"] == name)
        {
            return Err(BuffRuntimeError::Unsupported);
        }
        if entities
            .iter()
            .filter(|e| e["entityId"].as_i64() == Some(owner))
            .count()
            != 1
        {
            return Err(BuffRuntimeError::Invalid);
        }
        let source: Vec<&Value> = entities
            .iter()
            .filter(|e| e["entityId"].as_i64() == Some(attacker))
            .collect();
        if source.len() != 1 {
            return Err(BuffRuntimeError::Invalid);
        }
        let timeout = data["timeout"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or(BuffRuntimeError::Invalid)?;
        let overlap = data["overlapTimes"]
            .as_u64()
            .ok_or(BuffRuntimeError::Invalid)? as usize;
        let effect = PeriodicEnergy::new(data.clone(), json!(owner), source[0])
            .map_err(|_| BuffRuntimeError::Battle)?;
        let mut state = self.clone();
        let mut matching: Vec<u64> = state
            .periodic
            .iter()
            .filter_map(|(id, p)| {
                if p.owner == owner && p.name == name {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        matching.sort_unstable();
        if matching.len() > overlap {
            let old = matching[0];
            // The original clear() only removes buffs with an expiry timer.
            if state
                .callbacks
                .values()
                .any(|cb| matches!(cb,Callback::Expire(id) if *id==old))
            {
                let timers: Vec<u64> = state
                    .callbacks
                    .iter()
                    .filter_map(|(id, cb)| match cb {
                        Callback::Delay(v) | Callback::Periodic(v) | Callback::Expire(v)
                            if *v == old =>
                        {
                            Some(*id)
                        }
                        _ => None,
                    })
                    .collect();
                for timer in timers {
                    state.scheduler.cancel(timer);
                    state.callbacks.remove(&timer);
                }
                state.periodic.remove(&old);
                state.drop_empty_group(owner, &name);
            }
        }
        let buff = state.battle.next_id;
        state.battle.next_id = buff.checked_add(1).ok_or(BuffRuntimeError::Invalid)?;
        let delay = state
            .scheduler
            .schedule(effect.schedule.delay_ms / 1000.0, false)
            .map_err(|_| BuffRuntimeError::Timer)?;
        state.callbacks.insert(delay, Callback::Delay(buff));
        if timeout > 0.0 {
            let expiry = state
                .scheduler
                .schedule(timeout + 0.5, false)
                .map_err(|_| BuffRuntimeError::Timer)?;
            state.callbacks.insert(expiry, Callback::Expire(buff));
        }
        state.append_group(owner, &name);
        state.periodic.insert(
            buff,
            PeriodicEntry {
                owner,
                name,
                data,
                effect,
            },
        );
        *self = state;
        Ok(buff)
    }
    /// One scheduler update in seconds. Expirations run in registration order.
    pub fn advance(
        &mut self,
        entities: &mut Vec<Value>,
        dt: f64,
    ) -> Result<Vec<Value>, BuffRuntimeError> {
        let mut state = self.clone();
        let mut copy = entities.clone();
        let mut fired = Vec::new();
        let battle = &mut state.battle;
        let local = &mut state.local;
        let callbacks = &mut state.callbacks;
        let periodic = &mut state.periodic;
        let special = &mut state.special;
        let groups = &mut state.groups;
        let auto = state.auto;
        state
            .scheduler
            .update(dt, |scheduler, id| {
                match callbacks.get(&id).cloned().ok_or(SchedulerError::Invalid)? {
                    Callback::Normal(owner, kind, local_id, buff_id) => {
                        callbacks.remove(&id);
                        local.remove(&(owner, kind, local_id));
                        let name = battle
                            .snapshot(owner)
                            .iter()
                            .find(|v| v["id"].as_u64() == Some(buff_id) && v["kind"] == kind)
                            .and_then(|v| v["effect"].as_str())
                            .ok_or(SchedulerError::Invalid)?
                            .to_owned();
                        let actions = battle
                            .expire(&mut copy, owner, kind, buff_id)
                            .map_err(|_| SchedulerError::Invalid)?;
                        for action in actions {
                            let entity = copy
                                .iter()
                                .find(|e| e["entityId"].as_i64() == Some(owner))
                                .ok_or(SchedulerError::Invalid)?;
                            let notification = match action[0].as_str() {
                                Some("hpPct") => {
                                    Some(json!(["hpPct", entity["hpPct"], entity["died"]]))
                                }
                                Some("setTargetNearest") => {
                                    Some(json!(["setTargetNearest", entity["targetId"]]))
                                }
                                Some("setCurSkill") => Some(json!([
                                    "setCurSkill",
                                    entity["curSkillId"],
                                    entity["isManual"]
                                ])),
                                Some("setTimeout" | "clearTimeout") => None,
                                _ => return Err(SchedulerError::Invalid),
                            };
                            if let Some(notification) = notification {
                                fired.push(json!([
                                    "effectAction",
                                    owner,
                                    kind,
                                    buff_id,
                                    notification
                                ]));
                            }
                        }
                        sync_group(groups, battle, periodic, special, owner, &name);
                        fired.push(json!([owner, kind, buff_id]));
                    }
                    Callback::Delay(buff) => {
                        callbacks.remove(&id);
                        let entry = periodic.get_mut(&buff).ok_or(SchedulerError::Invalid)?;
                        let interval = entry
                            .effect
                            .activate_interval()
                            .ok_or(SchedulerError::Invalid)?
                            / 1000.0;
                        let timer = scheduler.schedule(interval, true)?;
                        callbacks.insert(timer, Callback::Periodic(buff));
                    }
                    Callback::Periodic(buff) => {
                        let blocked: std::collections::HashSet<i64> = periodic
                            .values()
                            .filter(|p| BuffBattle::AUTO_CLEAR_EFFECTS.contains(&p.name.as_str()))
                            .map(|p| p.owner)
                            .collect();
                        let entry = periodic.get_mut(&buff).ok_or(SchedulerError::Invalid)?;
                        let actions = entry
                            .effect
                            .tick_with(&mut copy, auto, |actors, id| {
                                let owner = id.as_i64().ok_or(
                                    crate::combat_periodic_energy::PeriodicEnergyError::Invalid,
                                )?;
                                if blocked.contains(&owner) {
                                    return Err(
                                        crate::combat_periodic_energy::PeriodicEnergyError::Invalid,
                                    );
                                }
                                let cancellations =
                                    battle.clear_auto_control(actors, owner).map_err(|_| {
                                        crate::combat_periodic_energy::PeriodicEnergyError::Invalid
                                    })?;
                                if let Some(order) = groups.get_mut(&owner) {
                                    order.retain(|name| {
                                        !BuffBattle::AUTO_CLEAR_EFFECTS.contains(&name.as_str())
                                    });
                                }
                                for cancellation in cancellations {
                                    let timer = cancellation[2][1].as_u64().ok_or(
                                        crate::combat_periodic_energy::PeriodicEnergyError::Invalid,
                                    )?;
                                    if let Some(global) = local.remove(&(owner, 1, timer)) {
                                        scheduler.cancel(global);
                                        callbacks.remove(&global);
                                    }
                                }
                                Ok(())
                            })
                            .map_err(|_| SchedulerError::Invalid)?;
                        fired.push(json!([entry.owner, 3, buff]));
                        for action in actions {
                            fired.push(json!(["periodicAction", action[0], action[1]]));
                        }
                    }
                    Callback::Expire(buff) => {
                        callbacks.remove(&id);
                        let expired = periodic.remove(&buff).ok_or(SchedulerError::Invalid)?;
                        sync_group(
                            groups,
                            battle,
                            periodic,
                            special,
                            expired.owner,
                            &expired.name,
                        );
                        let cancel: Vec<u64> = callbacks
                            .iter()
                            .filter_map(|(id, cb)| match cb {
                                Callback::Delay(v) | Callback::Periodic(v) if *v == buff => {
                                    Some(*id)
                                }
                                _ => None,
                            })
                            .collect();
                        for id in cancel {
                            scheduler.cancel(id);
                            callbacks.remove(&id);
                        }
                    }
                    Callback::SpecialExpire(buff) => {
                        callbacks.remove(&id);
                        let entry = special.remove(&buff).ok_or(SchedulerError::Invalid)?;
                        let index = copy
                            .iter()
                            .position(|e| e["entityId"].as_i64() == Some(entry.owner))
                            .ok_or(SchedulerError::Invalid)?;
                        let key = match entry.name.as_str() {
                            "unDizziness" => "unDizzinessRate",
                            "unSilence" => "unSilenceRate",
                            "unConfused" => "unConfusedRate",
                            _ => return Err(SchedulerError::Invalid),
                        };
                        let value = copy[index][key].as_f64().ok_or(SchedulerError::Invalid)?;
                        copy[index][key] = json!(value - 1.0);
                        sync_group(groups, battle, periodic, special, entry.owner, &entry.name);
                    }
                }
                Ok(())
            })
            .map_err(|_| BuffRuntimeError::Timer)?;
        *self = state;
        *entities = copy;
        Ok(fired)
    }
    pub fn timer_count(&self) -> usize {
        self.callbacks.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn buff(timeout: i64, overlap: i64) -> Value {
        json!({"type":2,"kindId":1,"effect":"attackBuff","timeout":timeout,"overlapTimes":overlap,"extra":{"symbol":"+","growth":0,"atk":10}})
    }
    #[test]
    fn removal_callback_clears_numeric_effect_and_cancels_timer() {
        let mut runtime = BuffRuntime::new();
        let mut entities = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        let mut effect = buff(2, 1);
        effect["effectType"] = json!(2);
        runtime
            .activate(&mut entities, 1, 2, vec![effect], json!({}), json!(1), &[])
            .unwrap();
        assert_eq!(entities[0]["atk"], 110.0);
        assert_eq!(runtime.timer_count(), 1);
        runtime
            .remove_effect_callback(
                &mut entities,
                1,
                &json!({"effect":"removeBuff","extra":{"effectType":2}}),
            )
            .unwrap();
        assert_eq!(entities[0]["atk"], 100.0);
        assert_eq!(runtime.timer_count(), 0);
        runtime.advance(&mut entities, 5.0).unwrap();
        runtime.advance(&mut entities, 5.0).unwrap();
        assert_eq!(entities[0]["atk"], 100.0);
    }
    #[test]
    fn unknown_catalog_id_does_not_change_state() {
        let mut b = BuffRuntime::new();
        let mut c = vec![json!({"entityId":1}), json!({"entityId":2})];
        let original = c.clone();
        let rows = vec![json!({"kindId":5})];
        let catalog = crate::combat_activate::BuffCatalog::new(&rows);
        assert!(b
            .activate_catalog(
                &mut c,
                1,
                2,
                &[json!(999)],
                &catalog,
                json!({}),
                json!(1),
                &[]
            )
            .is_err());
        assert_eq!(c, original);
        assert_eq!(b.battle.next_id, 1);
        assert_eq!(b.timer_count(), 0);
    }
    #[test]
    fn timers_apply_then_expire_in_scheduler_ticks() {
        let mut b = BuffRuntime::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        b.activate(&mut c, 1, 2, vec![buff(1, 2)], json!({}), json!(1), &[])
            .unwrap();
        assert_eq!(c[0]["atk"], 110.0);
        assert_eq!(b.timer_count(), 1);
        assert!(b.advance(&mut c, 0.5).unwrap().is_empty());
        assert!(b.advance(&mut c, 0.5).unwrap().is_empty());
        assert_eq!(b.advance(&mut c, 0.5).unwrap(), vec![json!([1, 2, 1])]);
        assert_eq!(c[0]["atk"], 100.0);
        assert_eq!(b.timer_count(), 0);
    }
    #[test]
    fn hp_expiry_returns_notification_with_final_state() {
        let mut runtime = BuffRuntime::new();
        let mut entities = vec![
            json!({"entityId":1,"hp":500,"maxHp":1000,"hpPct":50,"died":false}),
            json!({"entityId":2}),
        ];
        let mut effect = buff(1, 1);
        effect["effect"] = json!("hpBuff");
        effect["extra"] = json!({"symbol":"+","growth":0,"hp":100});
        runtime
            .activate(&mut entities, 1, 2, vec![effect], json!({}), json!(1), &[])
            .unwrap();
        assert_eq!(entities[0]["hpPct"], 60.0);
        runtime.advance(&mut entities, 0.5).unwrap();
        runtime.advance(&mut entities, 0.5).unwrap();
        assert_eq!(
            runtime.advance(&mut entities, 0.5).unwrap(),
            vec![
                json!(["effectAction", 1, 2, 1, ["hpPct", 50.0, false]]),
                json!([1, 2, 1])
            ]
        );
        assert_eq!(entities[0]["hpPct"], 50.0);
    }
    #[test]
    fn silence_expiry_returns_skill_reset_notification() {
        let mut runtime = BuffRuntime::new();
        let mut entities = vec![
            json!({"entityId":1,"curSkillId":0,"isManual":true}),
            json!({"entityId":2}),
        ];
        let effect = json!({"type":1,"kindId":1,"effect":"silence","timeout":1,"overlapTimes":1,"extra":{"status":"silence"}});
        runtime
            .activate(&mut entities, 1, 2, vec![effect], json!({}), json!(1), &[])
            .unwrap();
        runtime.advance(&mut entities, 0.5).unwrap();
        runtime.advance(&mut entities, 0.5).unwrap();
        assert_eq!(
            runtime.advance(&mut entities, 0.5).unwrap(),
            vec![
                json!(["effectAction", 1, 1, 1, ["setCurSkill", 0, false]]),
                json!([1, 1, 1])
            ]
        );
        assert_eq!(entities[0]["silence"], false);
    }
    #[test]
    fn replacing_overlapping_buff_cancels_old_timer() {
        let mut b = BuffRuntime::new();
        let mut c = vec![json!({"entityId":1,"atk":100}), json!({"entityId":2})];
        b.activate(
            &mut c,
            1,
            2,
            vec![buff(1, 0), buff(2, 0)],
            json!({}),
            json!(1),
            &[],
        )
        .unwrap();
        assert_eq!(c[0]["atk"], 110.0);
        assert_eq!(b.timer_count(), 1);
        b.advance(&mut c, 0.1).unwrap();
        assert!(b.advance(&mut c, 1.0).unwrap().is_empty());
        assert_eq!(b.advance(&mut c, 1.0).unwrap(), vec![json!([1, 2, 2])]);
        assert_eq!(c[0]["atk"], 100.0);
    }
}
