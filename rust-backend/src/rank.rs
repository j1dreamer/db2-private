//! Read-only rankings built from current persisted player progress.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Map, Value};
use std::path::Path;

fn number(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
        .unwrap_or(0)
}

fn score(p: &Value, kind: &str) -> i64 {
    match kind {
        "level" => number(&p["level"]),
        "star" => p["smapStarMap"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .flat_map(|v| v.as_object().into_iter().flat_map(|m| m.values()))
            .flat_map(|v| v.as_object().into_iter().flat_map(|m| m.values()))
            .map(number)
            .sum(),
        "playerTop5power" => {
            let mut powers: Vec<_> = p["team"]["roles"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .map(|r| number(&r["power"]))
                .collect();
            powers.sort_unstable_by(|a, b| b.cmp(a));
            powers.into_iter().take(5).sum()
        }
        "totalPower" => p["team"]["roles"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .map(|r| number(&r["power"]))
            .sum(),
        "achievement_point" => p
            .get("achievementPoint")
            .map(number)
            .unwrap_or_else(|| number(&p["task"]["achievementPoint"])),
        "endless_pass_id" => number(&p["endless"]["topPassId"]),
        _ if kind.starts_with("pay") => number(&p["vip"]["topUpGem"]),
        "cost_gem" => number(&p["costGem"]),
        "advancedPoint" => number(&p["point"]["advancedTimes"]),
        _ if kind.starts_with("endless_pass_id") => kind
            .strip_prefix("endless_pass_id")
            .and_then(|key| key.parse::<u64>().ok())
            .map(|key| number(&p["endless"]["otherTopPassIdMap"][key.to_string()]))
            .unwrap_or(0),
        _ => number(&p["rankScores"][kind]),
    }
}

fn public(p: &Value) -> Value {
    json!({"playerId":p["id"],"playerName":p.get("name").cloned().unwrap_or(json!("")),
        "playerLevel":p.get("level").cloned().unwrap_or(json!(1)),
        "playerPhotoInfo":p.get("photoInfo").cloned().unwrap_or(json!({})),
        "serverId":p.get("serverId").cloned().unwrap_or(json!(1)),
        "power":p.get("power").cloned().unwrap_or(json!(0)),
        "guildName":p.get("guildName").cloned().unwrap_or(json!("")),
        "atime":p.get("atime").or_else(||p.get("ctime")).cloned().unwrap_or(json!(0)),"isOnline":false})
}

pub fn query(
    path: &Path,
    own_id: i64,
    route: &str,
    args: &Map<String, Value>,
) -> rusqlite::Result<Value> {
    let kind = if route.ends_with("arenaTop50") {
        if args
            .get("isDaily")
            .is_some_and(|v| v.as_bool().unwrap_or(false))
        {
            "arena_daily".to_owned()
        } else {
            "arena".to_owned()
        }
    } else {
        args.get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let allowed = [
        "level",
        "star",
        "playerTop5power",
        "totalPower",
        "achievement_point",
        "endless_pass_id",
        "arena",
        "arena_daily",
    ];
    let family = [
        "endless_pass_id",
        "endless_pass_times",
        "pay",
        "cost_gem",
        "advancedPoint",
        "dial_svip_times",
        "sp_wish_times",
        "island_plunder_",
    ];
    if !kind.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || kind.len() > 100
        || !(allowed.contains(&kind.as_str())
            || family.iter().any(|p| kind.starts_with(p))
            || kind.contains("_score"))
    {
        return Ok(json!({"code":500,"msg":"Loại xếp hạng không hợp lệ"}));
    }
    let begin = args.get("begin").map(number).unwrap_or(0);
    let end = args.get("end").map(number).unwrap_or(49);
    if begin < 0 || end < begin || end > 10_000 || end - begin >= 100 {
        return Ok(json!({"code":500,"msg":"Vị trí xếp hạng không hợp lệ"}));
    }
    let server = match args.get("serverId") {
        None => 0,
        Some(v) => match v.as_i64().filter(|n| *n >= 0) {
            Some(v) => v,
            None => return Ok(json!({"code":500,"msg":"Server không hợp lệ"})),
        },
    };
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let own: Option<String> = conn
        .query_row("SELECT data FROM players WHERE id=?1", [own_id], |r| {
            r.get(0)
        })
        .optional()?;
    if own.is_none() {
        return Ok(json!({"code":500,"msg":"Chưa có nhân vật"}));
    }
    let mut stmt = conn.prepare("SELECT data FROM players")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut people = Vec::new();
    for row in rows {
        let raw = row?;
        let p: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if p["isBan"].as_bool().unwrap_or(false) || (server > 0 && number(&p["serverId"]) != server)
        {
            continue;
        }
        let value = if kind == "arena" {
            number(&p["arena"]["rank"])
        } else if kind == "arena_daily" {
            number(&p["arena"]["dailyRank"])
        } else {
            score(&p, &kind)
        };
        if value > 0 {
            people.push((p, value));
        }
    }
    if kind == "arena" {
        let mut stmt = conn.prepare("SELECT rank,data FROM arena_entries WHERE source='npc'")?;
        let npcs = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for npc in npcs {
            let (rank, raw) = npc?;
            let p: Value = serde_json::from_str(&raw).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            if server == 0 || number(&p["serverId"]) == server {
                people.push((p, rank));
            }
        }
    }
    people.sort_by(|a, b| {
        let ord = if kind == "arena" || kind == "arena_daily" {
            a.1.cmp(&b.1)
        } else {
            b.1.cmp(&a.1)
        };
        ord.then_with(|| number(&a.0["id"]).cmp(&number(&b.0["id"])))
    });
    let mine = people
        .iter()
        .enumerate()
        .find(|(_, v)| number(&v.0["id"]) == own_id);
    let my_rank = mine
        .map(|(i, v)| {
            if kind == "arena" || kind == "arena_daily" {
                v.1
            } else {
                (i + 1) as i64
            }
        })
        .unwrap_or(0);
    let my_value = mine.map(|(_, v)| v.1).unwrap_or(0);
    let list: Vec<Value> = people
        .iter()
        .enumerate()
        .skip(begin as usize)
        .take((end - begin + 1) as usize)
        .map(|(i, (p, value))| {
            let mut row = public(p);
            row["rank"] = if kind == "arena" || kind == "arena_daily" {
                json!(value)
            } else {
                json!(i + 1)
            };
            row["value"] = json!(value);
            row
        })
        .collect();
    Ok(json!({"code":200,"_temp":{"route":route,"list":list,"myRank":my_rank,"myValue":my_value}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn ranks_persisted_players_and_returns_the_callers_position() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-rank-{id}.sqlite"));
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT NOT NULL);")
            .unwrap();
        for (pid, level) in [(1, 30), (2, 100), (3, 50)] {
            let profile = json!({"id":pid,"name":format!("Player {pid}"),"level":level,"serverId":1,"team":{"roles":{}},"arena":{},"vip":{}});
            db.execute(
                "INSERT INTO players VALUES(?1,?2)",
                rusqlite::params![pid, profile.to_string()],
            )
            .unwrap();
        }
        drop(db);
        let args = serde_json::from_value(json!({"type":"level","begin":0,"end":1})).unwrap();
        let response = query(&path, 1, "logic.rankHandler.top50", &args).unwrap();
        assert_eq!(response["_temp"]["list"][0]["playerId"], 2);
        assert_eq!(response["_temp"]["list"][1]["playerId"], 3);
        assert_eq!(response["_temp"]["myRank"], 3);
        assert_eq!(response["_temp"]["myValue"], 30);
        std::fs::remove_file(path).unwrap();
    }
}
