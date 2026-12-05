//! Non-combat Xà Đạo resource actions; battle verification is not yet ported.
use crate::{combat_input::CombatInputs, inventory, rewards::Rewards};
use serde_json::{json, Map, Value};

#[derive(Debug)]
pub enum EndlessError {
    Invalid,
    Insufficient,
    Data,
}
fn number(v: &Value, k: &str) -> Result<i64, EndlessError> {
    v.get(k).and_then(Value::as_i64).ok_or(EndlessError::Data)
}
/// Apply the original daily reset before taking a response snapshot.
pub fn refresh(p: &mut Value) -> Result<(), EndlessError> {
    let day = p["privateDay"]
        .as_str()
        .ok_or(EndlessError::Data)?
        .to_owned();
    if p["privateEndlessDay"].as_str() != Some(day.as_str()) {
        let state = p["endless"].as_object_mut().ok_or(EndlessError::Data)?;
        for (k, v) in [
            ("fruitMapChallengeTimes", json!(0)),
            ("fruitMapBuyTimes", json!(0)),
            ("starSignMapChallengeTimes", json!(0)),
            ("setPursuitTeamTimesMap", json!({})),
        ] {
            state.insert(k.into(), v);
        }
        p["privateEndlessDay"] = json!(day);
        p["vip"]["endlessSkipTimes"] = json!(0);
        p["privatePursuitChanges"] = json!(0);
    }
    Ok(())
}
pub fn apply(
    rewards: &Rewards,
    combat: &CombatInputs,
    p: &mut Value,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<(), EndlessError> {
    let mut copy = p.clone();
    let config = &rewards.entities.constants()["server"]["MAP"]["CONSTS"];
    match action {
        "buyFruitMapTimes" => {
            if number(&copy, "level")? < number(config, "FRUIT_MAP_UNLOCK_NEED_LEVEL")? {
                return Err(EndlessError::Invalid);
            }
            let count = number(&copy["endless"], "fruitMapBuyTimes")?;
            if count < 0 || count >= number(config, "DAILY_BUY_FRUIT_MAP_TIMES")? {
                return Err(EndlessError::Invalid);
            }
            let cost = *[50, 100, 100, 150, 150]
                .get(count as usize)
                .ok_or(EndlessError::Data)?;
            inventory::consume(&mut copy, 102, cost, now)
                .map_err(|_| EndlessError::Insufficient)?;
            copy["endless"]["fruitMapBuyTimes"] = json!(count + 1);
        }
        "resetSetPursuitTeamTimes" | "setPursuitTeamIndexs" => {
            let bmap = args
                .get("bmapId")
                .and_then(Value::as_i64)
                .filter(|v| (401..=408).contains(v))
                .ok_or(EndlessError::Invalid)?;
            let top = if bmap == 401 {
                number(&copy["endless"], "topPassId")?
            } else {
                copy["endless"]["otherTopPassIdMap"][bmap.to_string()]
                    .as_i64()
                    .unwrap_or(0)
            };
            if number(&copy, "level")? < number(config, "ENDLESS_MORE_UNLOCK_NEED_LEVEL")?
                || top == 0
            {
                return Err(EndlessError::Invalid);
            }
            let times = copy["endless"]["setPursuitTeamTimesMap"][bmap.to_string()]
                .as_i64()
                .unwrap_or(0);
            if action == "setPursuitTeamIndexs" {
                if times >= number(config, "DAILY_PURSUIT_TIMES")? {
                    return Err(EndlessError::Invalid);
                }
                let indices = CombatInputs::validate_team(
                    &copy,
                    args.get("teamIndexs").unwrap_or(&Value::Null),
                    5,
                )
                .map_err(|_| EndlessError::Invalid)?;
                let empty = json!([]);
                let ship_values = args.get("shipIndexs").unwrap_or(&empty);
                combat
                    .build(&rewards.entities, &copy, &json!(indices), ship_values, now)
                    .map_err(|_| EndlessError::Invalid)?;
                let mut ships = Vec::new();
                for value in ship_values.as_array().ok_or(EndlessError::Invalid)? {
                    let value = match value {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        _ => return Err(EndlessError::Invalid),
                    };
                    ships.push(value);
                }
                for (other, assignment) in copy["endless"]["pursuitTeamMap"]
                    .as_object()
                    .ok_or(EndlessError::Data)?
                {
                    if other == &bmap.to_string() {
                        continue;
                    }
                    let occupied = |key: &str, selected: &[String]| -> Result<bool, EndlessError> {
                        let existing = assignment[key].as_array().ok_or(EndlessError::Data)?;
                        Ok(existing.iter().any(|v| {
                            let text = match v {
                                Value::Number(n) => n.to_string(),
                                Value::String(s) => s.clone(),
                                _ => String::new(),
                            };
                            selected.contains(&text)
                        }))
                    };
                    if occupied("teamIndexs", &indices)? || occupied("shipIndexs", &ships)? {
                        return Err(EndlessError::Invalid);
                    }
                }
                let team: Vec<i64> = indices
                    .iter()
                    .map(|x| x.parse().map_err(|_| EndlessError::Invalid))
                    .collect::<Result<_, _>>()?;
                let ship_ids: Vec<i64> = ships
                    .iter()
                    .map(|x| x.parse().map_err(|_| EndlessError::Invalid))
                    .collect::<Result<_, _>>()?;
                copy["endless"]["pursuitTeamMap"][bmap.to_string()] =
                    json!({"teamIndexs":team,"shipIndexs":ship_ids});
                copy["endless"]["setPursuitTeamTimesMap"][bmap.to_string()] = json!(times + 1);
                *p = copy;
                return Ok(());
            }
            if times == 0 {
                return Err(EndlessError::Invalid);
            }
            inventory::consume(
                &mut copy,
                102,
                number(config, "RESET_PURSUIT_TEAM_TIMES_COST_GEM")?,
                now,
            )
            .map_err(|_| EndlessError::Insufficient)?;
            copy["endless"]["setPursuitTeamTimesMap"][bmap.to_string()] = json!(0);
        }
        _ => return Err(EndlessError::Invalid),
    }
    *p = copy;
    Ok(())
}

/// Xà Đạo sweep rewards, assembled from the same ordered floor data as the server.
pub struct EndlessSweep {
    maps: Vec<Value>,
    vip: std::collections::HashMap<i64, Value>,
    plans: crate::map_rewards::MapRewards,
}
impl EndlessSweep {
    pub fn load(root: &std::path::Path) -> Result<Self, EndlessError> {
        let maps = crate::catalog::table(root, "smap")
            .map_err(|_| EndlessError::Data)?
            .into_iter()
            .filter(|r| r["bmapId"] == 401)
            .collect();
        let vip = crate::catalog::table(root, "vip")
            .map_err(|_| EndlessError::Data)?
            .into_iter()
            .map(|r| Ok((number(&r, "level")?, r)))
            .collect::<Result<_, EndlessError>>()?;
        let plans = crate::map_rewards::MapRewards::load(root).map_err(|_| EndlessError::Data)?;
        Ok(Self { maps, vip, plans })
    }
    pub fn skip_with(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, EndlessError> {
        let mut copy = p.clone();
        let top = number(&copy["endless"], "topPassId")?;
        if number(&copy, "level")? < 20 || top == 0 {
            return Err(EndlessError::Invalid);
        }
        let vip = &copy["vip"];
        let vip_level = number(vip, "level")?;
        let used = number(vip, "endlessSkipTimes")?;
        let limit = number(
            self.vip.get(&vip_level).ok_or(EndlessError::Data)?,
            "endlessSkipTimes",
        )?;
        if used >= limit {
            return Err(EndlessError::Invalid);
        }
        let gem = number(
            &rewards.entities.constants()["server"]["MAP"]["CONSTS"],
            "PASS_GET_GEM",
        )?;
        let mut plan = Vec::new();
        for map in &self.maps {
            if number(map, "no")? <= top {
                plan.extend(
                    self.plans
                        .plan_with(map, below)
                        .map_err(|_| EndlessError::Data)?,
                );
                let coin = map["coin"].as_i64().unwrap_or(0);
                if coin != 0 {
                    plan.push(json!({"entityId":101,"count":coin,"extra":{}}));
                }
                plan.push(json!({"entityId":102,"count":gem,"extra":{}}));
            }
        }
        let result = rewards
            .grant(&mut copy, &plan, now)
            .map_err(|_| EndlessError::Data)?;
        copy["vip"]["endlessSkipTimes"] = json!(used + 1);
        *p = copy;
        Ok(result)
    }
    pub fn skip(&self, rewards: &Rewards, p: &mut Value, now: i64) -> Result<Value, EndlessError> {
        use rand::Rng;
        let mut rng = rand::rngs::OsRng;
        self.skip_with(rewards, p, now, &mut |n| rng.gen_range(0..n))
    }
}
