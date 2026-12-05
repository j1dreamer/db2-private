//! SP campaign reward panels and atomic claim handling.
use crate::{
    activity_config, drops, inventory_grant::Entities, rewards::Rewards, storage::WriteError,
};
use rusqlite::{params, Transaction};
use serde_json::{json, Map, Value};

fn panel(
    b: &Value,
    class: i64,
    s: &Value,
    suffix: &str,
    typ: &str,
    title: &str,
    priority: i64,
    reach: Value,
    rows: Vec<(Value, Value)>,
) -> Result<Value, WriteError> {
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let name = format!("spEvent_{id}_{suffix}");
    let claimed = s["claims"][&name].as_array().cloned().unwrap_or_default();
    let reached = reach.as_object().ok_or(WriteError::Rejected)?;
    let mut rewards = Vec::new();
    for (i, (need, loot)) in rows.into_iter().enumerate() {
        let ready = need
            .as_object()
            .ok_or(WriteError::Rejected)?
            .iter()
            .all(|(k, v)| {
                reached.get(k).and_then(Value::as_i64).unwrap_or(0)
                    >= v.as_i64().unwrap_or(i64::MAX)
            });
        rewards.push(json!({"dropListDesc":activity_config::description(&loot).map_err(|_|WriteError::Rejected)?,"needMap":need,"status":if claimed.contains(&json!(i)){3}else if ready{2}else{1},"desc":""}));
    }
    let start = b["start"]
        .as_i64()
        .and_then(|v| v.checked_mul(1000))
        .ok_or(WriteError::Rejected)?;
    let end = b["end"]
        .as_i64()
        .and_then(|v| v.checked_mul(1000))
        .ok_or(WriteError::Rejected)?;
    Ok(
        json!({"name":name,"type":typ,"desc":title,"resId":126,"priority":priority,"start_time":start,"end_time":end,"reachMap":reach,"rewards":rewards,"spClassId":class,"privateSpBanner":id}),
    )
}
fn put(p: &mut Value, v: Value) -> Result<(), WriteError> {
    let name = v["name"].as_str().ok_or(WriteError::Rejected)?.to_owned();
    p["activity"]["map"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert(name, v);
    Ok(())
}
pub fn refresh(
    tx: &Transaction<'_>,
    p: &mut Value,
    b: &Value,
    entities: &Entities,
) -> Result<(), WriteError> {
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let role = b["roleId"].as_i64().ok_or(WriteError::Rejected)?;
    let class = entities.get(role).map_err(|_| WriteError::Rejected)?["classId"]
        .as_i64()
        .ok_or(WriteError::Rejected)?;
    let s = p["privateActivities"]["spCampaigns"][id].clone();
    let base = crate::sp_offers::base_id(id);
    let offers = b["offers"].as_array().cloned().unwrap_or_default();
    let wins:i64=tx.query_row("SELECT coalesce(sum(amount),0) FROM event_metrics WHERE player=?1 AND metric='adventure_wins' AND created>=?2 AND created<?3",params![p["id"].as_i64().ok_or(WriteError::Rejected)?,b["start"].as_i64().ok_or(WriteError::Rejected)?,b["end"].as_i64().ok_or(WriteError::Rejected)?],|r|r.get(0))?;
    let pass = wins
        .checked_mul(20)
        .and_then(|v| v.checked_add(s["passFilled"].as_i64().unwrap_or(0)))
        .ok_or(WriteError::Rejected)?;
    for (key, typ, need, progress, title, priority) in [
        (
            "login",
            "login",
            "loginDays",
            s["days"].as_array().ok_or(WriteError::Rejected)?.len() as i64,
            "Phúc lợi đăng nhập",
            400,
        ),
        (
            "pass",
            "taskActive",
            "taskActivePoint",
            pass,
            "SK Chiến lệnh",
            500,
        ),
    ] {
        let entries = b[key].as_array().ok_or(WriteError::Rejected)?;
        let unlock_id = base
            .checked_add(offers.len() as i64)
            .and_then(|v| v.checked_add(i64::from(key == "pass")))
            .ok_or(WriteError::Rejected)?;
        let unlock_key = format!("buyGoods_{unlock_id}");
        let unlocked =
            i64::from(s[format!("{key}Unlocked")] == true || b[format!("{key}UnlockGem")] == 0);
        let mut basic = Vec::new();
        let mut advanced = Vec::new();
        for row in entries {
            let target = row["target"].as_i64().ok_or(WriteError::Rejected)?;
            basic.push((json!({need:target}), row["base"].clone()));
            advanced.push((
                json!({need:target,unlock_key.clone():1}),
                row["advanced"].clone(),
            ));
        }
        put(
            p,
            panel(
                b,
                class,
                &s,
                key,
                typ,
                title,
                priority,
                json!({need:progress}),
                basic,
            )?,
        )?;
        put(
            p,
            panel(
                b,
                class,
                &s,
                &format!("{key}Advanced"),
                &format!("{typ}Advanced"),
                &format!("{title} · Tinh anh"),
                priority + 1,
                json!({need:progress,unlock_key:unlocked}),
                advanced,
            )?,
        )?;
    }
    let topup = b["topup"]
        .as_array()
        .ok_or(WriteError::Rejected)?
        .iter()
        .map(|r| {
            Ok((
                json!({"topUpMoney":r["target"].as_i64().ok_or(WriteError::Rejected)?}),
                r["rewards"].clone(),
            ))
        })
        .collect::<Result<Vec<_>, WriteError>>()?;
    put(
        p,
        panel(
            b,
            class,
            &s,
            "topup",
            "topUpMoney",
            "Phúc lợi tiêu vé nạp",
            600,
            json!({"topUpMoney":s["credit"]}),
            topup,
        )?,
    )?;
    if b["heroReward"].as_array().is_some_and(|v| !v.is_empty()) {
        let mut owns = false;
        for row in p["team"]["roles"]
            .as_object()
            .ok_or(WriteError::Rejected)?
            .values()
        {
            let kind = row["kindId"].as_i64().ok_or(WriteError::Rejected)?;
            if entities.get(kind).map_err(|_| WriteError::Rejected)?["classId"].as_i64()
                == Some(class)
            {
                owns = true;
                break;
            }
        }
        put(
            p,
            panel(
                b,
                class,
                &s,
                "heroReward",
                "heroReward",
                "Sở hữu tướng · quà danh hiệu",
                550,
                json!({"ownsBannerHero":i64::from(owns)}),
                vec![(json!({"ownsBannerHero":1}), b["heroReward"].clone())],
            )?,
        )?;
    }
    let day = s["gemDay"].as_str().ok_or(WriteError::Rejected)?;
    let mut reach = Map::new();
    let mut entries = Vec::new();
    for (i, row) in offers.iter().enumerate() {
        let key = format!("buyGoods_{}", base + i as i64);
        let used = s["offers"][format!("{day}:{i}")].as_i64().unwrap_or(0);
        reach.insert(key.clone(), json!(used));
        entries.push((
            json!({key:used.checked_add(1).ok_or(WriteError::Rejected)?}),
            row["rewards"].clone(),
        ));
    }
    if !entries.is_empty() {
        let mut dto = panel(
            b,
            class,
            &s,
            "offers",
            "buyGoods",
            "Quà giá trị · vé nạp / Gem",
            300,
            Value::Object(reach),
            entries,
        )?;
        for (i, row) in dto["rewards"]
            .as_array_mut()
            .ok_or(WriteError::Rejected)?
            .iter_mut()
            .enumerate()
        {
            let used = s["offers"][format!("{day}:{i}")].as_i64().unwrap_or(0);
            let limit = offers[i]["limit"].as_i64().ok_or(WriteError::Rejected)?;
            row["desc"] = json!(format!(
                "Đã mua {used}/{limit} · Còn {}",
                (limit - used).max(0)
            ));
            row["buyMaxTimes"] = json!(limit);
            row["buyTimes"] = json!(used);
            row["status"] = json!(if used < limit { 1 } else { 3 });
        }
        put(p, dto)?;
    }
    Ok(())
}
pub fn claim(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    name: &str,
    index: usize,
    now: i64,
) -> Result<Value, WriteError> {
    let (_, b) = crate::sp_banner::current(tx, now)?;
    let b = b.ok_or(WriteError::Rejected)?;
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let dto = &p["activity"]["map"][name];
    if dto["privateSpBanner"] != id || name.ends_with("_offers") {
        return Err(WriteError::Rejected);
    }
    let row = dto["rewards"]
        .as_array()
        .and_then(|v| v.get(index))
        .ok_or(WriteError::Rejected)?;
    if row["status"] != 2 {
        return Err(WriteError::Rejected);
    }
    let loot = drops::description(&row["dropListDesc"]).map_err(|_| WriteError::Rejected)?;
    let claims = p["privateActivities"]["spCampaigns"][id]["claims"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let indices = claims
        .entry(name)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or(WriteError::Rejected)?;
    if indices.contains(&json!(index)) {
        return Err(WriteError::Rejected);
    }
    indices.push(json!(index));
    rewards
        .grant(p, &loot, now)
        .map_err(|_| WriteError::Rejected)
}

/// Buy missing pass points only during the last two days of the current banner.
pub fn fill_pass(
    tx: &Transaction<'_>,
    p: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<(), WriteError> {
    let name = args
        .get("activityName")
        .and_then(Value::as_str)
        .ok_or(WriteError::Rejected)?;
    let (_, banner) = crate::sp_banner::current(tx, now)?;
    let b = banner.ok_or(WriteError::Rejected)?;
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let dto = &p["activity"]["map"][name];
    if dto["type"] != "taskActive" || dto["privateSpBanner"] != id {
        return Err(WriteError::Rejected);
    }
    if p["privateActivities"]["spCampaigns"][id]["passUnlocked"] != true && b["passUnlockGem"] != 0
    {
        return Err(WriteError::Rejected);
    }
    let end = b["end"]
        .as_i64()
        .and_then(|v| v.checked_mul(1000))
        .ok_or(WriteError::Rejected)?;
    if end.checked_sub(now).ok_or(WriteError::Rejected)? > 2 * 86_400_000 {
        return Err(WriteError::Rejected);
    }
    let target = b["pass"]
        .as_array()
        .and_then(|v| v.last())
        .and_then(|v| v["target"].as_i64())
        .ok_or(WriteError::Rejected)?;
    let current = dto["reachMap"]["taskActivePoint"]
        .as_i64()
        .ok_or(WriteError::Rejected)?;
    let missing = target
        .checked_sub(current)
        .ok_or(WriteError::Rejected)?
        .max(0);
    if missing > 0 {
        crate::inventory::consume(
            p,
            102,
            missing.checked_mul(2).ok_or(WriteError::Rejected)?,
            now,
        )
        .map_err(|_| WriteError::Rejected)?;
        let filled = p["privateActivities"]["spCampaigns"][id]["passFilled"]
            .as_i64()
            .unwrap_or(0);
        p["privateActivities"]["spCampaigns"][id]["passFilled"] =
            json!(filled.checked_add(missing).ok_or(WriteError::Rejected)?);
    }
    Ok(())
}
