//! Chapter star chests and special-map purchase; battle operations are separate.
use crate::{catalog, drops, inventory, rewards::Rewards};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum MapActionError {
    Invalid,
    Data,
    Insufficient,
}
pub struct MapActions {
    big: HashMap<i64, Value>,
    small: Vec<Value>,
    vip: HashMap<i64, Value>,
    stage: crate::stage_rules::StageRules,
    plans: crate::map_rewards::MapRewards,
    role_progress: crate::team_equipment::TeamEquipment,
}
fn n(v: &Value, k: &str) -> Result<i64, MapActionError> {
    v[k].as_i64().ok_or(MapActionError::Data)
}
impl MapActions {
    pub fn load(root: &Path) -> Result<Self, MapActionError> {
        let big = catalog::table(root, "bmap")
            .map_err(|_| MapActionError::Data)?
            .into_iter()
            .filter(|r| r["type"].as_i64().is_some_and(|v| (1..=6).contains(&v)))
            .map(|r| Ok((n(&r, "kindId")?, r)))
            .collect::<Result<_, MapActionError>>()?;
        let small = catalog::table(root, "smap").map_err(|_| MapActionError::Data)?;
        let vip = catalog::table(root, "vip")
            .map_err(|_| MapActionError::Data)?
            .into_iter()
            .map(|r| Ok((n(&r, "level")?, r)))
            .collect::<Result<_, MapActionError>>()?;
        let stage = crate::stage_rules::StageRules::load(root).map_err(|_| MapActionError::Data)?;
        let plans = crate::map_rewards::MapRewards::load(root).map_err(|_| MapActionError::Data)?;
        let role_progress =
            crate::team_equipment::TeamEquipment::load(root).map_err(|_| MapActionError::Data)?;
        Ok(Self {
            role_progress,
            big,
            small,
            vip,
            stage,
            plans,
        })
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        settings: &Value,
        now: i64,
    ) -> Result<Value, MapActionError> {
        let mut copy = p.clone();
        let constants = rewards.entities.constants();
        let mut temp = Map::new();
        match action {
            "buyMapType5Times" => {
                if n(&copy, "level")? < n(&constants["client"]["CONSTS"]["UNLOCK_LEVEL"], "SIX")? {
                    return Err(MapActionError::Invalid);
                }
                let vip = &copy["vip"];
                let lvl = n(vip, "level")?;
                let times = vip
                    .get("buyMapType5Times")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let max = n(
                    self.vip.get(&lvl).ok_or(MapActionError::Data)?,
                    "buyMapType5TimesTimes",
                )?;
                if times < 0 || times >= max {
                    return Err(MapActionError::Invalid);
                }
                let costs = constants["server"]["MAP"]["CONSTS"]["BUY_MAP_TYPE5_TIMES_COST_GEMS"]
                    .as_array()
                    .filter(|v| !v.is_empty())
                    .ok_or(MapActionError::Data)?;
                let cost = costs[((times + 1) as usize).min(costs.len() - 1)]
                    .as_i64()
                    .ok_or(MapActionError::Data)?;
                inventory::consume(&mut copy, 102, cost, now)
                    .map_err(|_| MapActionError::Insufficient)?;
                copy["vip"]["buyMapType5Times"] = json!(times + 1);
            }
            "resetSmapTimes" => {
                let local = match args.get("isAd") {
                    None => false,
                    Some(v) => v.as_bool().ok_or(MapActionError::Invalid)?,
                };
                let sid = args
                    .get("smapId")
                    .and_then(Value::as_i64)
                    .filter(|v| (1..=1_000_000_000).contains(v))
                    .ok_or(MapActionError::Invalid)?;
                self.stage
                    .check(&rewards.entities, &copy, sid, now)
                    .map_err(|_| MapActionError::Invalid)?;
                let (bmap, _) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
                let typ = n(bmap, "type")?;
                let bid = n(bmap, "kindId")?;
                if typ != 1 && typ != 2 {
                    return Err(MapActionError::Invalid);
                }
                let (maximum, current) = self
                    .stage
                    .limit(&copy, sid)
                    .map_err(|_| MapActionError::Data)?;
                if maximum.is_some_and(|max| current < max) {
                    return Err(MapActionError::Invalid);
                }
                let lvl = n(&copy["vip"], "level")?;
                let key = sid.to_string();
                let typkey = typ.to_string();
                let bidkey = bid.to_string();
                let times = copy["vip"]["resetSmapTimesTimesMap"][&typkey][&bidkey][&key]
                    .as_i64()
                    .unwrap_or(0);
                if local {
                    crate::player_ops::consume_boost(&mut copy, 1, now)
                        .map_err(|_| MapActionError::Invalid)?;
                } else {
                    let max = n(
                        self.vip.get(&lvl).ok_or(MapActionError::Data)?,
                        "resetSmapTimesTimes",
                    )?;
                    if times < 0 || times >= max {
                        return Err(MapActionError::Invalid);
                    }
                    let costs = constants["server"]["MAP"]["CONSTS"]["RESET_SMAP_COST_GEMS"]
                        .as_array()
                        .filter(|v| !v.is_empty())
                        .ok_or(MapActionError::Data)?;
                    let cost = costs[((times + 1) as usize).min(costs.len() - 1)]
                        .as_i64()
                        .ok_or(MapActionError::Data)?;
                    inventory::consume(&mut copy, 102, cost, now)
                        .map_err(|_| MapActionError::Insufficient)?;
                }
                // Python's nested() creates the counter dictionaries even for a free reset.
                let vip = copy["vip"].as_object_mut().ok_or(MapActionError::Data)?;
                let root = vip
                    .entry("resetSmapTimesTimesMap")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                let row = root
                    .entry(&typkey)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?
                    .entry(&bidkey)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                if !local {
                    row.insert(key.clone(), json!(times + 1));
                }
                let root = copy["smapTimesMap"]
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                let row = root
                    .entry(typkey)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?
                    .entry(bidkey)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                row.insert(key, json!(0));
                temp.insert("privateLocalReward".into(), json!(local));
            }
            "receiveBmapAward" => {
                let arg = |k: &str| {
                    args.get(k)
                        .and_then(Value::as_i64)
                        .filter(|v| (1..=1_000_000_000).contains(v))
                        .ok_or(MapActionError::Invalid)
                };
                let id = arg("bmapId")?;
                let threshold = arg("star")?;
                let needs = constants["server"]["MAP"]["CONSTS"]["NORMAL_TYPE_BOX_NEED_STARS"]
                    .as_array()
                    .ok_or(MapActionError::Data)?;
                let idx = needs
                    .iter()
                    .position(|v| v.as_i64() == Some(threshold))
                    .ok_or(MapActionError::Invalid)?;
                let bmap = self.big.get(&id).ok_or(MapActionError::Invalid)?;
                let typ = n(bmap, "type")?;
                let mut total = 0i64;
                for map in &self.small {
                    if map["bmapId"].as_i64() != Some(id)
                        || !(map["repeatable"].as_bool().unwrap_or(false)
                            || map["repeatable"].as_i64().is_some_and(|n| n != 0))
                    {
                        continue;
                    }
                    let sid = n(map, "kindId")?;
                    total += copy["smapStarMap"][typ.to_string()][id.to_string()][sid.to_string()]
                        .as_i64()
                        .unwrap_or(0);
                }
                if total < threshold
                    || copy["bmapBoxReceivedMap"][id.to_string()][threshold.to_string()]
                        .as_bool()
                        .unwrap_or(false)
                {
                    return Err(MapActionError::Invalid);
                }
                let box_key = format!("box{}", idx + 1);
                let desc = bmap
                    .get(&box_key)
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!(""));
                let mut plan = drops::description(&desc).map_err(|_| MapActionError::Data)?;
                let has_boxes = (1..=3).any(|i| {
                    bmap.get(format!("box{i}"))
                        .and_then(Value::as_str)
                        .is_some_and(|s| !s.is_empty())
                });
                if has_boxes {
                    let key = format!("stars{threshold}");
                    let mut bonus = settings
                        .get(&key)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if threshold == 14 || threshold == 21 {
                        bonus.retain(|r| !matches!(r["entityId"].as_i64(), Some(1 | 2)));
                        bonus.push(json!({"entityId":1,"count":if threshold==14{10000}else{20000},"extra":{}}));
                    }
                    plan.extend(bonus);
                }
                let earned = rewards
                    .grant(&mut copy, &plan, now)
                    .map_err(|_| MapActionError::Data)?;
                let groups = copy["bmapBoxReceivedMap"]
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                let row = groups
                    .entry(id.to_string())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                row.insert(threshold.to_string(), json!(true));
                temp.insert("entityCountMap".into(), earned);
            }
            _ => return Err(MapActionError::Invalid),
        }
        *p = copy;
        Ok(Value::Object(temp))
    }
}

impl MapActions {
    pub fn skip_with(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        args: &Map<String, Value>,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, MapActionError> {
        let count = args
            .get("times")
            .and_then(Value::as_i64)
            .filter(|v| (1..=100).contains(v))
            .ok_or(MapActionError::Invalid)?;
        let sid = args
            .get("smapId")
            .and_then(Value::as_i64)
            .filter(|v| (1..=1_000_000_000).contains(v))
            .ok_or(MapActionError::Invalid)?;
        let mut copy = p.clone();
        self.stage
            .check(&rewards.entities, &copy, sid, now)
            .map_err(|_| MapActionError::Invalid)?;
        let (b, s) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
        let typ = n(b, "type")?;
        let bid = n(b, "kindId")?;
        if crate::stage_rules::stars(&copy, typ, bid, sid) < 3 {
            return Err(MapActionError::Invalid);
        }
        let (maximum, current) = self
            .stage
            .limit(&copy, sid)
            .map_err(|_| MapActionError::Data)?;
        if maximum.is_some_and(|m| current + count > m) {
            return Err(MapActionError::Invalid);
        }
        let ap = s["actionPoint"].as_i64().unwrap_or(0);
        let cost = ap.checked_mul(count).ok_or(MapActionError::Data)?;
        let points = n(&copy, "actionPoint")?;
        if points < cost {
            return Err(MapActionError::Insufficient);
        }
        copy["actionPoint"] = json!(points - cost);
        let map = copy["smapTimesMap"]
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let chapter = map
            .entry(typ.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?
            .entry(bid.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let used = chapter
            .get(&sid.to_string())
            .and_then(Value::as_i64)
            .unwrap_or(0);
        chapter.insert(sid.to_string(), json!(used + count));
        crate::state::refresh_time(&mut copy, now).map_err(|_| MapActionError::Data)?;
        inventory::consume(&mut copy, 102, count, now).map_err(|_| MapActionError::Insufficient)?;
        let mut results = Vec::new();
        for _ in 0..count {
            let plan = self
                .plans
                .plan_with(s, below)
                .map_err(|_| MapActionError::Data)?;
            results.push(
                rewards
                    .grant(&mut copy, &plan, now)
                    .map_err(|_| MapActionError::Data)?,
            );
        }
        let multiplier = if typ == 1 || typ == 2 { 3 } else { 10 };
        let coin = s["coin"]
            .as_i64()
            .unwrap_or(0)
            .checked_mul(count * multiplier)
            .ok_or(MapActionError::Data)?;
        if coin > 0 {
            rewards
                .grant(
                    &mut copy,
                    &[json!({"entityId":101,"count":coin,"extra":{}})],
                    now,
                )
                .map_err(|_| MapActionError::Data)?;
        }
        let xp = ap
            .checked_mul(count * multiplier)
            .ok_or(MapActionError::Data)?;
        rewards
            .experience(&mut copy, xp)
            .map_err(|_| MapActionError::Data)?;
        let mut remaining = xp.checked_mul(5).ok_or(MapActionError::Data)?;
        let mut extra = Vec::new();
        for kind in [20004, 20003, 20002, 20001] {
            let entity = rewards
                .entities
                .get(kind)
                .map_err(|_| MapActionError::Data)?;
            let value = n(&entity["extra"], "roleExp")?;
            if value <= 0 {
                return Err(MapActionError::Data);
            }
            let mut amount = remaining / value;
            if kind == 20001 && remaining % value != 0 {
                amount += 1
            }
            if amount > 0 {
                extra.push(json!({"entityId":kind,"count":amount,"extra":{}}));
                remaining = (remaining - amount * value).max(0);
            }
        }
        let earned = rewards
            .grant(&mut copy, &extra, now)
            .map_err(|_| MapActionError::Data)?;
        *p = copy;
        Ok(json!({"entityCountMapList":results,"extraEntityCountMap":earned}))
    }
    pub fn skip(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, MapActionError> {
        use rand::Rng;
        let mut rng = rand::rngs::OsRng;
        self.skip_with(rewards, p, args, now, &mut |n| rng.gen_range(0..n))
    }
    pub fn stage_type(&self, sid: i64) -> Result<i64, MapActionError> {
        let (b, _) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
        n(b, "type")
    }
}

impl MapActions {
    /// Prepare a server-owned adventure run. Persistence and replay verification are separate.
    pub fn begin_with(
        &self,
        rewards: &Rewards,
        combat: &crate::combat_input::CombatInputs,
        p: &mut Value,
        args: &Map<String, Value>,
        prior: Option<&Value>,
        now: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Value, MapActionError> {
        let sid = args
            .get("smapId")
            .and_then(Value::as_i64)
            .filter(|v| (1..=1_000_000_000).contains(v))
            .ok_or(MapActionError::Invalid)?;
        let mut copy = p.clone();
        self.stage
            .check(&rewards.entities, &copy, sid, now)
            .map_err(|_| MapActionError::Invalid)?;
        let (b, s) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
        let typ = n(b, "type")?;
        let bid = n(b, "kindId")?;
        let indices = crate::combat_input::CombatInputs::validate_team(
            &copy,
            args.get("teamIndexs").unwrap_or(&Value::Null),
            5,
        )
        .map_err(|_| MapActionError::Invalid)?;
        if bid == 303 {
            let allowed = rewards.entities.constants()["client"]["CONSTS"]["FEMALE_CLASS_IDS"]
                .as_array()
                .ok_or(MapActionError::Data)?;
            for idx in &indices {
                let kind = copy["team"]["roles"][idx]["kindId"]
                    .as_i64()
                    .ok_or(MapActionError::Data)?;
                let role = rewards
                    .entities
                    .get(kind)
                    .map_err(|_| MapActionError::Data)?;
                if !allowed.contains(&role["classId"]) {
                    return Err(MapActionError::Invalid);
                }
            }
        }
        let zone = s["mobZone2"]
            .as_array()
            .filter(|v| !v.is_empty())
            .or_else(|| s["mobZone1"].as_array())
            .ok_or(MapActionError::Data)?;
        let mob = zone
            .last()
            .and_then(Value::as_i64)
            .ok_or(MapActionError::Data)?;
        let mut abandoned = false;
        if let Some(prior) = prior.filter(|x| x["expires"].as_i64().is_some_and(|v| v > now / 1000))
        {
            let run = &prior["data"];
            if run["smapId"].as_i64() == Some(sid) && run["indices"] == json!(indices) {
                let show = run["rewards"]
                    .as_array()
                    .ok_or(MapActionError::Data)?
                    .iter()
                    .map(|r| r["entityId"].clone())
                    .collect::<Vec<_>>();
                return Ok(
                    json!({"run":run,"reuse":true,"abandoned":false,"temp":{"seed":run["seed"],"showEntityIdsMap":{mob.to_string():show}}}),
                );
            }
            abandoned = true;
        }
        let (maximum, current) = self
            .stage
            .limit(&copy, sid)
            .map_err(|_| MapActionError::Data)?;
        if maximum.is_some_and(|m| current + 1 > m) {
            return Err(MapActionError::Invalid);
        }
        let ap = s["actionPoint"].as_i64().unwrap_or(0);
        let available = n(&copy, "actionPoint")?;
        if available < ap {
            return Err(MapActionError::Insufficient);
        }
        copy["actionPoint"] = json!(available - ap);
        let counters = copy["smapTimesMap"]
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let chapter = counters
            .entry(typ.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?
            .entry(bid.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let used = chapter
            .get(&sid.to_string())
            .and_then(Value::as_i64)
            .unwrap_or(0);
        chapter.insert(sid.to_string(), json!(used + 1));
        crate::state::refresh_time(&mut copy, now).map_err(|_| MapActionError::Data)?;
        let seed = below(2147483646) + 1;
        if seed > 2147483646 {
            return Err(MapActionError::Data);
        }
        let plan = self
            .plans
            .plan_with(s, below)
            .map_err(|_| MapActionError::Data)?;
        let team = combat
            .build(&rewards.entities, &copy, &json!(indices), &json!([]), now)
            .map_err(|_| MapActionError::Data)?;
        let show = plan
            .iter()
            .map(|r| r["entityId"].clone())
            .collect::<Vec<_>>();
        let run = json!({"smapId":sid,"indices":indices,"team":team,"snapshot":copy,"rewards":plan,"seed":seed});
        *p = copy;
        Ok(
            json!({"run":run,"reuse":false,"abandoned":abandoned,"temp":{"seed":seed,"showEntityIdsMap":{mob.to_string():show}}}),
        )
    }
}

impl MapActions {
    /// Validate a completed run and prepare trusted inputs for a future Rust replay engine.
    /// A caller must not grant a winning reward without independently verifying this payload.
    pub fn prepare_finish(
        &self,
        rewards: &Rewards,
        combat: &crate::combat_input::CombatInputs,
        p: &Value,
        args: &Map<String, Value>,
        run: &Value,
        expires: i64,
        now: i64,
    ) -> Result<Value, MapActionError> {
        let star = args
            .get("star")
            .and_then(Value::as_i64)
            .filter(|v| (0..=3).contains(v))
            .ok_or(MapActionError::Invalid)?;
        let tick = args
            .get("tickNumber")
            .and_then(Value::as_i64)
            .filter(|v| (0..=10000).contains(v))
            .ok_or(MapActionError::Invalid)?;
        let seed = args
            .get("seed")
            .and_then(Value::as_i64)
            .filter(|v| (1..=2147483647).contains(v))
            .ok_or(MapActionError::Invalid)?;
        if expires.checked_mul(1000).ok_or(MapActionError::Data)? < now
            || run["seed"].as_i64() != Some(seed)
        {
            return Err(MapActionError::Invalid);
        }
        let indices = crate::combat_input::CombatInputs::validate_team(
            p,
            args.get("teamIndexs").unwrap_or(&Value::Null),
            5,
        )
        .map_err(|_| MapActionError::Invalid)?;
        if run["indices"] != json!(indices) {
            return Err(MapActionError::Invalid);
        }
        let empty = json!({});
        let mut first = args.get("manualRecordMap1").unwrap_or(&empty).clone();
        let mut second = args.get("manualRecordMap2").unwrap_or(&empty).clone();
        crate::combat_input::validate_records(&first).map_err(|_| MapActionError::Invalid)?;
        crate::combat_input::validate_records(&second).map_err(|_| MapActionError::Invalid)?;
        let ships = args.get("shipIdxs").unwrap_or(&Value::Null);
        let mut team = combat
            .build(
                &rewards.entities,
                &run["snapshot"],
                &json!(indices),
                ships,
                now,
            )
            .map_err(|_| MapActionError::Invalid)?;
        team["roles"] = run["team"]["roles"].clone();
        let sid = n(run, "smapId")?;
        let (_, map) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
        if map["mobZoneCount"] == 1 {
            first = second;
            second = json!({});
        }
        Ok(
            json!({"star":star,"tickNumber":tick,"payload":{"team":team,"smapId":sid,"seed":seed,"manualRecordMap1":first,"manualRecordMap2":second}}),
        )
    }
}

impl MapActions {
    /// Apply only a server-verified replay result. No network route currently calls this:
    /// the Rust combat verifier has not been implemented and client outcomes are untrusted.
    pub fn finish_verified(
        &self,
        rewards: &Rewards,
        combat: &crate::combat_input::CombatInputs,
        p: &mut Value,
        args: &Map<String, Value>,
        run: &Value,
        expires: i64,
        now: i64,
        verified: &Value,
    ) -> Result<Value, MapActionError> {
        let prepared = self.prepare_finish(rewards, combat, p, args, run, expires, now)?;
        let star = prepared["star"].as_i64().ok_or(MapActionError::Data)?;
        if star == 0
            || verified["isWin"] != true
            || verified["star"].as_i64() != Some(star)
            || verified["tickNumber"] != prepared["tickNumber"]
        {
            return Err(MapActionError::Invalid);
        }
        let mut copy = p.clone();
        let sid = n(run, "smapId")?;
        let (big, small) = self.stage.maps(sid).map_err(|_| MapActionError::Invalid)?;
        let typ = n(big, "type")?;
        let bid = n(big, "kindId")?;
        let root = copy["smapStarMap"]
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let chapter = root
            .entry(typ.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?
            .entry(bid.to_string())
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(MapActionError::Data)?;
        let old = chapter
            .get(&sid.to_string())
            .and_then(Value::as_i64)
            .unwrap_or(0);
        chapter.insert(sid.to_string(), json!(old.max(star)));
        let plan = run["rewards"].as_array().ok_or(MapActionError::Data)?;
        let entities = rewards
            .grant(&mut copy, plan, now)
            .map_err(|_| MapActionError::Data)?;
        let multiplier = if typ == 1 || typ == 2 { 3 } else { 10 };
        let coins = small["coin"]
            .as_i64()
            .unwrap_or(0)
            .checked_mul(multiplier)
            .ok_or(MapActionError::Data)?;
        if coins > 0 {
            rewards
                .grant(
                    &mut copy,
                    &[json!({"entityId":101,"count":coins,"extra":{}})],
                    now,
                )
                .map_err(|_| MapActionError::Data)?;
        }
        let xp = small["actionPoint"]
            .as_i64()
            .unwrap_or(0)
            .checked_mul(multiplier)
            .ok_or(MapActionError::Data)?;
        rewards
            .experience(&mut copy, xp)
            .map_err(|_| MapActionError::Data)?;
        let role_xp = small["roleExp"]
            .as_i64()
            .unwrap_or(0)
            .checked_mul(multiplier)
            .ok_or(MapActionError::Data)?;
        let indices = run["indices"]
            .as_array()
            .ok_or(MapActionError::Data)?
            .iter()
            .map(|v| v.as_str().map(str::to_string).ok_or(MapActionError::Data))
            .collect::<Result<Vec<_>, _>>()?;
        self.role_progress
            .gain_battle_exp(&rewards.entities, &mut copy, &indices, role_xp)
            .map_err(|_| MapActionError::Data)?;
        *p = copy;
        Ok(json!({"entityCountMap":entities,"star":star}))
    }
}
