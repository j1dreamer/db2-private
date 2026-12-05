//! Integrates the periodic energy callback with resource transitions. Scheduling
//! remains driven by the battle engine; this is not a complete battle replay.
use crate::{combat_character, combat_dynamic_energy, combat_dynamic_schedule::DynamicSchedule};
use serde_json::Value;
#[derive(Debug)]
pub enum PeriodicEnergyError {
    Invalid,
    Schedule,
    Energy,
    Character,
}
#[derive(Clone)]
pub struct PeriodicEnergy {
    pub schedule: DynamicSchedule,
    data: Value,
    target_id: Value,
}
impl PeriodicEnergy {
    pub fn new(
        data: Value,
        target_id: Value,
        attacker: &Value,
    ) -> Result<Self, PeriodicEnergyError> {
        if !matches!(data["dynamicType"].as_i64(), Some(4 | 5)) || target_id.is_null() {
            return Err(PeriodicEnergyError::Invalid);
        }
        let schedule =
            DynamicSchedule::new(&data, attacker).map_err(|_| PeriodicEnergyError::Schedule)?;
        Ok(Self {
            schedule,
            data,
            target_id,
        })
    }
    pub fn activate_interval(&mut self) -> Option<f64> {
        self.schedule.timeout()
    }
    /// Executes one scheduler interval atomically. Commands/events are in game order.
    pub fn tick(
        &mut self,
        entities: &mut Vec<Value>,
        auto: bool,
    ) -> Result<Vec<Value>, PeriodicEnergyError> {
        self.tick_with(entities, auto, |_, _| Err(PeriodicEnergyError::Invalid))
    }
    /// The callback clears control effects at the exact point requested by MP
    /// recovery, before subsequent skills and team members are processed.
    pub fn tick_with<F>(
        &mut self,
        entities: &mut Vec<Value>,
        auto: bool,
        mut clear_control: F,
    ) -> Result<Vec<Value>, PeriodicEnergyError>
    where
        F: FnMut(&mut Vec<Value>, &Value) -> Result<(), PeriodicEnergyError>,
    {
        let mut schedule = self.schedule.clone();
        if !schedule.tick() {
            return Ok(Vec::new());
        }
        let mut copy = entities.clone();
        let matches: Vec<usize> = copy
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                if c["entityId"] == self.target_id {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();
        if matches.len() != 1 {
            return Err(PeriodicEnergyError::Invalid);
        }
        let target = &copy[matches[0]];
        let team: Vec<Value> = copy
            .iter()
            .filter(|c| c["teamId"] == target["teamId"] && c["died"] == false)
            .cloned()
            .collect();
        let commands = combat_dynamic_energy::tick(target, &team, &self.data)
            .map_err(|_| PeriodicEnergyError::Energy)?;
        let mut events = Vec::new();
        for command in commands {
            let op = command[0].as_str().ok_or(PeriodicEnergyError::Invalid)?;
            let id = &command[1];
            let matches: Vec<usize> = copy
                .iter()
                .enumerate()
                .filter_map(|(i, c)| if &c["entityId"] == id { Some(i) } else { None })
                .collect();
            if matches.len() != 1 {
                return Err(PeriodicEnergyError::Invalid);
            }
            let amount = command[2].as_f64().ok_or(PeriodicEnergyError::Invalid)?;
            let result =
                combat_character::apply(&mut copy[matches[0]], op, amount, true, false, auto)
                    .map_err(|_| PeriodicEnergyError::Character)?;
            for ev in result["actions"]
                .as_array()
                .ok_or(PeriodicEnergyError::Invalid)?
            {
                let mut ev = ev.clone();
                if op == "recoverMp" && ev[0] == "setMp" {
                    ev.as_array_mut().ok_or(PeriodicEnergyError::Invalid)?.pop();
                }
                if ev[0] == "autoClearControl" {
                    clear_control(&mut copy, id)?;
                }
                if ev[0] == "setCurSkill" {
                    copy[matches[0]]["curSkillId"] = ev[1].clone();
                    copy[matches[0]]["isManual"] = serde_json::json!(false);
                }
                events.push(serde_json::json!([id, ev]));
            }
        }
        *entities = copy;
        self.schedule = schedule;
        Ok(events)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn role(id: i64, team: i64, mp: i64, died: bool) -> Value {
        json!({"entityId":id,"teamId":team,"died":died,"type":"role","mp":mp,"maxMp":100,"mpPct":mp,"addMpRecoverRate":0,"keepMp":0,"mpSkillId":0,"isSummon":false})
    }
    #[test]
    fn periodic_team_energy_updates_only_living_allies() {
        let data = json!({"dynamicType":5,"timeout":4,"skillLevel":1,"extra":{"times":2,"delay":0,"mp":20}});
        let mut p = PeriodicEnergy::new(data, json!(1), &role(1, 1, 20, false)).unwrap();
        let mut c = vec![
            role(1, 1, 20, false),
            role(2, 1, 90, false),
            role(3, 1, 10, true),
            role(4, 2, 10, false),
        ];
        assert!(p.tick(&mut c, false).unwrap().is_empty());
        assert_eq!(p.activate_interval(), Some(2000.0));
        assert_eq!(p.tick(&mut c, false).unwrap().len(), 2);
        assert_eq!(c[0]["mp"], 40.0);
        assert_eq!(c[1]["mp"], 100.0);
        assert_eq!(c[2]["mp"], 10);
        assert_eq!(c[3]["mp"], 10);
        p.tick(&mut c, false).unwrap();
        assert_eq!(c[0]["mp"], 60.0);
        assert!(p.tick(&mut c, false).unwrap().is_empty());
    }
    #[test]
    fn invalid_actor_does_not_consume_tick_or_modify_state() {
        let data = json!({"dynamicType":5,"timeout":4,"skillLevel":1,"extra":{"times":1,"mp":20}});
        let mut p = PeriodicEnergy::new(data, json!(1), &role(1, 1, 20, false)).unwrap();
        p.activate_interval();
        let mut bad = vec![role(1, 1, 20, false), role(1, 1, 50, false)];
        let before = bad.clone();
        assert!(p.tick(&mut bad, false).is_err());
        assert_eq!(before, bad);
        assert_eq!(p.schedule.times, 0);
    }
    #[test]
    fn unsupported_auto_control_clear_does_not_consume_tick() {
        let data = json!({"dynamicType":4,"timeout":4,"skillLevel":1,"extra":{"times":1,"mp":20}});
        let mut actor = role(1, 1, 90, false);
        actor["mpSkillId"] = json!(123);
        actor["fightSkills"] = json!({"123":{"data":{"autoClearControl":true}}});
        let mut p = PeriodicEnergy::new(data, json!(1), &actor).unwrap();
        p.activate_interval();
        let mut entities = vec![actor];
        let before = entities.clone();
        assert!(p.tick(&mut entities, true).is_err());
        assert_eq!(entities, before);
        assert_eq!(p.schedule.times, 0);
    }
}
