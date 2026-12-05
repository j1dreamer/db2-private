#![recursion_limit = "256"]
//! Local prototype only: validates socket deduplication and transactional persistence.
use db2_protocol::{
    auth::AccountStore,
    awakening::Awakening,
    crafting::Crafting,
    drops::DropTables,
    gear::Gear,
    inventory_grant::Entities,
    network::{router, AppState},
    package, packages,
    progression::InitialProgress,
    rewards::Rewards,
    role_evolution::Evolution,
    role_star::RoleStar,
    ship_upgrade::ShipProgress,
    soul::SoulProgress,
    task_claim::Claims,
    tasks::Tasks,
    team_equipment::TeamEquipment,
    training::Training,
};
use futures_util::{SinkExt, StreamExt};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{path::Path, sync::Arc};
use tokio_tungstenite::{connect_async, tungstenite::Message};
fn request(mut id: u16, route: &str, body: Value) -> Vec<u8> {
    let mut req = vec![0];
    while id >= 128 {
        req.push((id as u8) | 0x80);
        id >>= 7;
    }
    req.push(id as u8);
    req.push(route.len() as u8);
    req.extend_from_slice(route.as_bytes());
    req.extend(serde_json::to_vec(&body).unwrap());
    package(4, &req).unwrap()
}
async fn recv(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
) -> Value {
    let frame = ws.next().await.unwrap().unwrap().into_data();
    let p = packages(&frame).unwrap();
    let mut offset = 1;
    while p[0].1[offset] & 0x80 != 0 {
        offset += 1;
    }
    serde_json::from_slice(&p[0].1[offset + 1..]).unwrap()
}
#[tokio::test]
async fn box_rpc_is_atomic_and_duplicate_request_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("game.sqlite3");
    let mut profile = json!({"id":1,"serverId":1,"guildId":0,"honourPoint":20,"honourReceivedMap":{},"extra":{},"level":100,"power":0,"vip":{"level":0},"smapStarMap":{},"task":{"daily":{},"main":{},"achievement":{},"dailyActivePoint":40,"weeklyActivePoint":0,"achievementPoint":0,"receivedPointMap":{"daily":{},"weekly":{}}},"actionPoint":60,"skillPoint":10,"timesMaxMap":{"actionPoint":60,"skillPoint":10},"nextRecoverTimeMap":{"actionPoint":0,"skillPoint":0},"coin":5000010,"gem":5000,"costGem":0,"friendshipUnlockMap":{},"bag":{"lastIdx":18,"items":{"1":{"idx":1,"kindId":351,"count":1,"dropListDesc":"101x5"},"2":{"idx":2,"kindId":21003,"count":1},"3":{"idx":3,"kindId":351,"count":1,"dropListDesc":"101x3"},"4":{"idx":4,"kindId":351,"count":1,"dropListDesc":"121x1","selectCount":1},"5":{"idx":5,"kindId":70101,"count":1,"star":1,"increaseTimes":0},"6":{"idx":6,"kindId":80101,"count":100},"7":{"idx":7,"kindId":50010,"count":130},"8":{"idx":8,"kindId":902,"count":1,"level":1,"star":1,"skillLevel":1,"experience":0,"nextLevelExp":100,"attr":{"hp":40,"atk":0,"def":0,"mdef":0},"power":34},"9":{"idx":9,"kindId":108,"count":200},"10":{"idx":10,"kindId":60001,"count":1,"skillInfo":{"critRate":{"level":1}},"cacheSkillInfo":{}},"11":{"idx":11,"kindId":60007,"count":100},"12":{"idx":12,"kindId":61011,"count":1,"level":1,"attrValue":0.001},"13":{"idx":13,"kindId":61201,"count":20},"14":{"idx":14,"kindId":61001,"count":20},"15":{"idx":15,"kindId":20001,"count":3},"16":{"idx":16,"kindId":31,"count":100},"17":{"idx":17,"kindId":39,"count":100},"18":{"idx":18,"kindId":50550,"count":100}}},"team":{"roles":{},"friendshipAttr":{},"titleAttr":{}},"shop":{}});
    profile["name"] = json!("Goku");
    profile["buyGoodsTimesMap"] = json!({});
    profile["extra"]["mails"] = json!([
        {"_id":"reward","status":1,"isSys":true,"dropList":[{"entityId":121,"count":1,"extra":{}}]},
        {"_id":"plain","status":1,"isSys":false,"dropList":[]}
    ]);
    profile["endless"] = json!({"topPassId":3,"otherTopPassIdMap":{},"fruitMapBuyTimes":0,"setPursuitTeamTimesMap":{},"pursuitTeamMap":{}});
    profile["smapStarMap"] = json!({"1":{"101":{"10101":3,"10102":3,"10104":3,"10106":3,"10108":3,"10110":3,"10112":3,"10114":3}}});
    profile["bmapBoxReceivedMap"] = json!({});
    profile["experience"] = json!(0);
    profile["nextLevelExp"] = json!(1);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    use chrono::TimeZone;
    let today = (chrono::Utc.timestamp_millis_opt(now_ms).single().unwrap()
        + chrono::Duration::hours(7))
    .format("%Y-%m-%d")
    .to_string();
    profile["privateDailyVoucherDay"] = json!(today);
    profile["privateLocalBoosts"] = json!({"1":{"day":today,"expires":now_ms+3600000}});
    profile["smapTimesMap"] = json!({"1":{"101":{"10102":10}}});
    let tables = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tables");
    let entities = Entities::load(&tables).unwrap();
    let init = InitialProgress::load(&tables).unwrap();
    let mut role = init.create(&entities, &profile, 105501, 2, 20).unwrap();
    role["level"] = json!(50);
    let skill_kind = role["skills"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    profile["team"]["roles"]["2"] = role;
    {
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE accounts(id INTEGER PRIMARY KEY,name TEXT UNIQUE NOT NULL,salt TEXT NOT NULL,password TEXT NOT NULL);CREATE TABLE sessions(token TEXT PRIMARY KEY,account INTEGER,expires INTEGER NOT NULL);CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL);CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER);CREATE TABLE audit(id INTEGER PRIMARY KEY,created INTEGER,action TEXT,detail TEXT);CREATE TABLE task_counters(player INTEGER,name TEXT,period TEXT,value INTEGER,PRIMARY KEY(player,name,period));CREATE TABLE chat_messages(id INTEGER PRIMARY KEY,kind INTEGER,scope INTEGER,data TEXT);CREATE TABLE task_claims(player INTEGER,task INTEGER,period TEXT,PRIMARY KEY(player,task,period));CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);CREATE TABLE adventure_runs(player INTEGER PRIMARY KEY,data TEXT,expires INTEGER);").unwrap();
        db.execute(
            "INSERT INTO chat_messages(kind,scope,data) VALUES(1,1,?1)",
            [r#"{"words":"xin chào"}"#],
        )
        .unwrap();
        db.execute(
            "INSERT INTO chat_messages(kind,scope,data) VALUES(1,2,?1)",
            [r#"{"words":"khác server"}"#],
        )
        .unwrap();
        db.execute("INSERT INTO players VALUES(1,1,?1)", [profile.to_string()])
            .unwrap();
        db.execute(
            "INSERT INTO players VALUES(2,2,?1)",
            [json!({"id":2,"userId":2,"extra":{"mails":[]}}).to_string()],
        )
        .unwrap();
        db.execute_batch("CREATE TABLE notifications(id INTEGER PRIMARY KEY,account INTEGER,event TEXT NOT NULL,data TEXT NOT NULL)").unwrap();
        db.execute_batch("CREATE TABLE giftcodes(code TEXT PRIMARY KEY,gem INTEGER NOT NULL,expires INTEGER NOT NULL,max_uses INTEGER NOT NULL); CREATE TABLE redemptions(code TEXT,player INTEGER,PRIMARY KEY(code,player));").unwrap();
        db.execute_batch("CREATE TABLE activity_claims(player INTEGER,name TEXT,period TEXT,idx INTEGER,PRIMARY KEY(player,name,period,idx));").unwrap();
        db.execute_batch("CREATE TABLE events(id TEXT PRIMARY KEY,data TEXT NOT NULL);CREATE TABLE event_claims(event TEXT,player INTEGER,PRIMARY KEY(event,player));CREATE TABLE event_window_claims(event TEXT,player INTEGER,period TEXT,PRIMARY KEY(event,player,period));CREATE TABLE event_tier_claims(event TEXT,player INTEGER,period TEXT,idx INTEGER,PRIMARY KEY(event,player,period,idx));").unwrap();
        db.execute_batch("CREATE TABLE recruit_periods(name TEXT,period TEXT,end INTEGER,ranking TEXT,settled INTEGER DEFAULT 0,PRIMARY KEY(name,period));CREATE TABLE recruit_scores(name TEXT,period TEXT,player INTEGER,score INTEGER,PRIMARY KEY(name,period,player));").unwrap();
    }
    let auth = AccountStore::open(&path).unwrap();
    auth.register("tester", "password").unwrap();
    let (_, token) = auth.login("tester", "password").unwrap().unwrap();
    drop(auth);
    let tables = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tables");
    let rewards = Arc::new(Rewards::load(&tables).unwrap());
    let tasks = Arc::new(Tasks::load(&tables).unwrap());
    let claims = Arc::new(Claims::load(&tables).unwrap());
    let drops = Arc::new(DropTables::load(&tables).unwrap());
    let crafting = Arc::new(Crafting::load(&tables).unwrap());
    let ships = Arc::new(ShipProgress::load(&tables).unwrap());
    let souls = Arc::new(SoulProgress::load(&tables).unwrap());
    let awakening = Arc::new(Awakening::load(&tables).unwrap());
    let training = Arc::new(Training::load(&tables).unwrap());
    let stars = Arc::new(RoleStar::load(&tables).unwrap());
    let team_equipment = Arc::new(TeamEquipment::load(&tables).unwrap());
    let evolution = Arc::new(Evolution::load(&tables).unwrap());
    let gear = Arc::new(Gear::load(&tables).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let dbpath = path.clone();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            router(AppState {
                database: dbpath,
                host: addr.ip().to_string(),
                port: addr.port(),
                rewards: Some(rewards),
                tasks: Some(tasks),
                claims: Some(claims),
                drops: Some(drops),
                crafting: Some(crafting),
                ships: Some(ships),
                souls: Some(souls),
                awakening: Some(awakening),
                training: Some(training),
                stars: Some(stars),
                team_equipment: Some(team_equipment),
                evolution: Some(evolution),
                gear: Some(gear),
                map_actions: Some(Arc::new(
                    db2_protocol::map_actions::MapActions::load(&tables).unwrap(),
                )),
                endless_sweep: Some(Arc::new(
                    db2_protocol::endless::EndlessSweep::load(&tables).unwrap(),
                )),
                combat_inputs: Some(Arc::new(
                    db2_protocol::combat_input::CombatInputs::load(&tables).unwrap(),
                )),
                friendships: Some(Arc::new(
                    db2_protocol::friendship::Friendships::load(&tables).unwrap(),
                )),
                player_ops: Some(Arc::new(
                    db2_protocol::player_ops::PlayerOps::load(&tables).unwrap(),
                )),
            }),
        )
        .await
        .unwrap()
    });
    let (mut ws, _) = connect_async(format!("ws://{addr}/")).await.unwrap();
    ws.send(Message::Binary(
        package(1, br#"{"sys":{}}"#).unwrap().into(),
    ))
    .await
    .unwrap();
    ws.next().await.unwrap().unwrap();
    ws.send(Message::Binary(package(2, b"").unwrap().into()))
        .await
        .unwrap();
    ws.next().await.unwrap().unwrap();
    ws.send(Message::Binary(
        request(
            1,
            "connector.entryHandler.entry",
            json!({"token":token,"serverId":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            2,
            "logic.playerHandler.useItem",
            json!({"bagIndex":1,"itemCount":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(6, "connector.playerHandler.entry", json!({"playerId":2})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(3, "connector.playerHandler.entry", json!({"playerId":1})).into(),
    ))
    .await
    .unwrap();
    let entry = recv(&mut ws).await;
    assert_eq!(entry["code"], 200);
    ws.send(Message::Binary(
        request(
            96,
            "logic.mailHandler.receive",
            json!({"mailId":"reward","isSys":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let mail_reward = recv(&mut ws).await;
    assert_eq!(mail_reward["code"], 200);
    assert_eq!(mail_reward["_temp"]["entityCountMap"]["121"], 1);
    ws.send(Message::Binary(
        request(
            97,
            "logic.mailHandler.receive",
            json!({"mailId":"reward","isSys":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(98, "logic.mailHandler.read", json!({"mailId":"plain"})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(99, "logic.mailHandler.removeAllRead", json!({})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            100,
            "logic.mailHandler.send",
            json!({"targetId":1,"content":"hi"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            101,
            "logic.mailHandler.send",
            json!({"targetId":2,"content":"<bad>"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            102,
            "logic.mailHandler.send",
            json!({"targetId":2,"content":"  Xin chào  "}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::io::Read;
    let raw = STANDARD.decode(entry["player"].as_str().unwrap()).unwrap();
    let mut decoder = flate2::read::GzDecoder::new(raw.as_slice());
    let mut contents = String::new();
    decoder.read_to_string(&mut contents).unwrap();
    let decoded: Value = serde_json::from_str(&contents).unwrap();
    assert_eq!(decoded["id"], 1);
    {
        let db = Connection::open(&path).unwrap();
        for id in ["reward", "live-test"] {
            let notice = json!({"mail":{"_id":id,"body":"Thông báo"}}).to_string();
            db.execute(
                "INSERT INTO notifications(account,event,data) VALUES(1,'onNewMail',?1)",
                [notice],
            )
            .unwrap();
        }
    }
    let pushed = tokio::time::timeout(std::time::Duration::from_secs(5), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data();
    let packets = packages(&pushed).unwrap();
    let body = packets[0].1;
    assert_eq!(body[0], 6);
    let route_len = body[1] as usize;
    assert_eq!(&body[2..2 + route_len], b"onNewMail");
    let notice: Value = serde_json::from_slice(&body[2 + route_len..]).unwrap();
    assert_eq!(notice["mail"]["_id"], "live-test");
    // Model ten seconds of elapsed time without slowing the test down.
    {
        let db = Connection::open(&path).unwrap();
        let raw: String = db
            .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
            .unwrap();
        let mut p: Value = serde_json::from_str(&raw).unwrap();
        let current = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        p["privateOnlineClock"] = json!(current - 10_000);
        p["activity"] = json!({"map":{"online_reward":{"reachMap":{"onlineSeconds":0},"rewards":[{"status":1,"needMap":{"onlineSeconds":10}}]}}});
        db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
            .unwrap();
    }
    ws.send(Message::Binary(
        request(
            94,
            "logic.playerHandler.incOnlineTime",
            json!({"seconds":10}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let online = recv(&mut ws).await;
    assert_eq!(online["code"], 200);
    assert_eq!(
        online["activity"]["map"]["online_reward"]["rewards"][0]["status"],
        2
    );
    ws.send(Message::Binary(
        request(
            95,
            "logic.playerHandler.incOnlineTime",
            json!({"seconds":10}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        decoded["extra"]["chat"]["worldList"],
        json!([{"words":"xin chào"}])
    );
    assert!(decoded["atime"].as_i64().unwrap() > 0);
    assert!(!decoded["task"]["daily"].as_object().unwrap().is_empty());
    assert!(decoded["privateDay"].is_string());
    let action = request(
        4,
        "logic.playerHandler.useItem",
        json!({"bagIndex":1,"itemCount":1}),
    );
    ws.send(Message::Binary(action.clone().into()))
        .await
        .unwrap();
    let first = recv(&mut ws).await;
    assert_eq!(first["coin"], 5_000_015);
    assert!(first["bag"]["items"]["1"].is_null());
    assert_eq!(first["_temp"]["entityCountMap"]["101"], 5);
    ws.send(Message::Binary(action.into())).await.unwrap();
    assert_eq!(recv(&mut ws).await, first);
    ws.send(Message::Binary(
        request(
            5,
            "logic.playerHandler.useItem",
            json!({"bagIndex":1,"itemCount":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(10, "logic.playerHandler.useAllBox", json!({})).into(),
    ))
    .await
    .unwrap();
    let bulk = recv(&mut ws).await;
    assert_eq!(bulk["code"], 200);
    assert_eq!(bulk["_temp"]["entityCountMap"]["101"], 3);
    ws.send(Message::Binary(
        request(
            11,
            "logic.playerHandler.receiveHonourReward",
            json!({"level":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let honour = recv(&mut ws).await;
    assert_eq!(honour["code"], 200);
    assert_eq!(honour["_temp"]["entityCountMap"]["97"], 30);
    ws.send(Message::Binary(
        request(
            12,
            "logic.playerHandler.receiveHonourReward",
            json!({"level":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let claim = request(
        7,
        "logic.playerHandler.receiveTaskActiveAward",
        json!({"type":"daily","point":"30"}),
    );
    ws.send(Message::Binary(claim.clone().into()))
        .await
        .unwrap();
    let claimed = recv(&mut ws).await;
    assert_eq!(claimed["code"], 200);
    assert_eq!(claimed["_temp"]["entityCountMap"]["101"], 1_500_000);
    ws.send(Message::Binary(claim.into())).await.unwrap();
    assert_eq!(recv(&mut ws).await, claimed);
    ws.send(Message::Binary(
        request(
            8,
            "logic.playerHandler.receiveTaskActiveAward",
            json!({"type":"daily","point":30}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            9,
            "logic.playerHandler.useItem",
            json!({"bagIndex":2,"itemCount":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let potion = recv(&mut ws).await;
    assert_eq!(potion["code"], 200);
    assert_eq!(potion["actionPoint"], 120);
    let rate = "logic.bagHandler.increaseArtifactUpgradeStarSuccessRate";
    for id in 13..=14 {
        ws.send(Message::Binary(
            request(id, rate, json!({"bagIndex":5})).into(),
        ))
        .await
        .unwrap();
        assert_eq!(recv(&mut ws).await["code"], 200);
    }
    ws.send(Message::Binary(
        request(15, rate, json!({"bagIndex":5})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            16,
            "logic.bagHandler.upgradeStarArtifact",
            json!({"bagIndex":5}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let upgraded = recv(&mut ws).await;
    assert_eq!(upgraded["code"], 200);
    assert_eq!(upgraded["_temp"]["isSuccess"], true);
    ws.send(Message::Binary(
        request(17, "logic.bagHandler.composeRole", json!({"classId":1})).into(),
    ))
    .await
    .unwrap();
    let made = recv(&mut ws).await;
    assert_eq!(made["code"], 200);
    assert_eq!(made["_temp"]["entityCountMap"]["100102"], 1);
    ws.send(Message::Binary(
        request(18, "logic.bagHandler.composeRole", json!({"classId":1})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            19,
            "logic.bagHandler.addShipExperience",
            json!({"bagIndex":8,"experience":100}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let ship = recv(&mut ws).await;
    assert_eq!(ship["code"], 200);
    assert_eq!(ship["bag"]["items"]["8"]["level"], 2);
    ws.send(Message::Binary(
        request(20, "logic.bagHandler.resetCapsule", json!({"bagIndex":10})).into(),
    ))
    .await
    .unwrap();
    let reset = recv(&mut ws).await;
    assert_eq!(reset["code"], 200);
    let rolled = reset["bag"]["items"]["10"]["cacheSkillInfo"].clone();
    assert!(!rolled.as_object().unwrap().is_empty());
    ws.send(Message::Binary(
        request(
            21,
            "logic.bagHandler.saveResetCapsule",
            json!({"bagIndex":10,"isSave":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let saved = recv(&mut ws).await;
    assert_eq!(saved["code"], 200);
    assert_eq!(saved["bag"]["items"]["10"]["skillInfo"], rolled);
    ws.send(Message::Binary(
        request(
            22,
            "logic.bagHandler.upgradeStarSign",
            json!({"bagIndex":12}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let upgrade_sign = recv(&mut ws).await;
    assert_eq!(upgrade_sign["code"], 200);
    assert_eq!(upgrade_sign["bag"]["items"]["12"]["level"], 2);
    ws.send(Message::Binary(
        request(
            23,
            "logic.bagHandler.decomposeStarSign",
            json!({"bagIndexs":[12]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let decompose = recv(&mut ws).await;
    assert_eq!(decompose["code"], 200);
    assert_eq!(decompose["_temp"]["entityCountMap"]["61002"], 2);
    ws.send(Message::Binary(
        request(
            24,
            "logic.bagHandler.sell",
            json!({"bagIndexs":[15],"itemCounts":[2]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let sale = recv(&mut ws).await;
    assert_eq!(sale["code"], 200);
    assert_eq!(sale["_temp"]["entityCountMap"]["101"], 320);
    ws.send(Message::Binary(
        request(
            25,
            "logic.bagHandler.sell",
            json!({"bagIndexs":[4],"itemCounts":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            26,
            "logic.teamHandler.soulRole",
            json!({"teamIndex":2,"type":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let soul = recv(&mut ws).await;
    assert_eq!(soul["code"], 200);
    assert_eq!(soul["team"]["roles"]["2"]["soulLevelMap"]["1"], 1);
    let rate = "logic.teamHandler.increaseAwakeLevelUpgradeSuccessRate";
    for id in 27..=29 {
        ws.send(Message::Binary(
            request(id, rate, json!({"teamIndex":2})).into(),
        ))
        .await
        .unwrap();
        assert_eq!(recv(&mut ws).await["code"], 200);
    }
    ws.send(Message::Binary(
        request(30, rate, json!({"teamIndex":2})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            31,
            "logic.teamHandler.upgradeRoleAwakeLevel",
            json!({"teamIndex":2}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let awake = recv(&mut ws).await;
    assert_eq!(awake["code"], 200);
    assert_eq!(awake["_temp"]["isSuccess"], true);
    ws.send(Message::Binary(
        request(
            32,
            "logic.teamHandler.upgradeRoleSkill",
            json!({"teamIndex":2,"skillKindId":skill_kind}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let skill = recv(&mut ws).await;
    assert_eq!(skill["code"], 200);
    assert_eq!(skill["skillPoint"], 9);
    ws.send(Message::Binary(
        request(
            33,
            "logic.teamHandler.upgradeRoleStar",
            json!({"teamIndex":3}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let upgraded_role = recv(&mut ws).await;
    assert_eq!(upgraded_role["code"], 200);
    assert_eq!(upgraded_role["_temp"]["preRole"]["star"], 2);
    assert_eq!(upgraded_role["team"]["roles"]["3"]["star"], 3);
    let bulk_route = "logic.teamHandler.privateUpgradeAllToFive";
    ws.send(Message::Binary(
        request(34, bulk_route, json!({"preview":true})).into(),
    ))
    .await
    .unwrap();
    let preview = recv(&mut ws).await;
    assert_eq!(preview["code"], 200);
    assert_eq!(preview["_temp"]["preview"], true);
    assert_eq!(preview["_temp"]["starsGained"], 1);
    ws.send(Message::Binary(
        request(35, bulk_route, json!({"preview":false})).into(),
    ))
    .await
    .unwrap();
    let applied = recv(&mut ws).await;
    assert_eq!(applied["code"], 200);
    assert_eq!(applied["_temp"]["starsGained"], 1);
    assert_eq!(applied["team"]["roles"]["3"]["star"], 4);
    ws.send(Message::Binary(
        request(
            36,
            "logic.teamHandler.useExpItem",
            json!({"teamIndex":3,"bagIndex":15,"itemCount":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let xp = recv(&mut ws).await;
    assert_eq!(xp["code"], 200);
    assert_eq!(xp["team"]["roles"]["3"]["level"], 3);
    ws.send(Message::Binary(
        request(
            37,
            "logic.teamHandler.upgradeEquipment",
            json!({"teamIndex":3,"equipmentType":"evlItem_1"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let equip = recv(&mut ws).await;
    assert_eq!(equip["code"], 200);
    assert_eq!(
        equip["team"]["roles"]["3"]["equipments"]["evlItem_1"]["level"],
        2
    );
    ws.send(Message::Binary(
        request(38, "logic.teamHandler.resetRole", json!({"teamIndex":3})).into(),
    ))
    .await
    .unwrap();
    let reset_role = recv(&mut ws).await;
    assert_eq!(reset_role["code"], 200);
    assert_eq!(reset_role["_temp"]["entityCountMap"]["101"], 420110);
    assert_eq!(reset_role["team"]["roles"]["3"]["star"], 2);
    ws.send(Message::Binary(
        request(39, "logic.teamHandler.resetRole", json!({"teamIndex":3})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            40,
            "logic.teamHandler.equipArtifact",
            json!({"teamIndex":2,"bagIndex":5}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let equip = recv(&mut ws).await;
    assert_eq!(equip["code"], 200);
    assert_eq!(
        equip["team"]["roles"]["2"]["equipments"]["artifactItem_1"]["star"],
        2
    );
    ws.send(Message::Binary(
        request(
            41,
            "logic.teamHandler.unEquipArtifact",
            json!({"teamIndex":2,"equipmentType":"artifactItem_1"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let unequip = recv(&mut ws).await;
    assert_eq!(unequip["code"], 200);
    ws.send(Message::Binary(
        request(
            42,
            "logic.playerHandler.setHideEqpt",
            json!({"isHideEqpt":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(43, "logic.playerHandler.buyActionPoint", json!({})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(90, "logic.pointHandler.adReward", json!({})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(91, "logic.playerHandler.viewAd", json!({"type":4})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(92, "logic.pointHandler.adReward", json!({})).into(),
    ))
    .await
    .unwrap();
    let reward = recv(&mut ws).await;
    assert_eq!(reward["code"], 200);
    assert_eq!(reward["_temp"]["entityCountMap"]["119"], 1);
    ws.send(Message::Binary(
        request(93, "logic.pointHandler.adReward", json!({})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            44,
            "logic.teamHandler.unlockFriendship",
            json!({"friendShipId":999999999,"classId":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(45, "logic.endlessHandler.buyFruitMapTimes", json!({})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            46,
            "logic.endlessHandler.setPursuitTeamIndexs",
            json!({"bmapId":401,"teamIndexs":[2],"shipIndexs":[]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    let db = Connection::open(&path).unwrap();
    let stored: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(stored["coin"], 1_365_238);
    assert_eq!(stored["team"]["roles"]["3"]["level"], 1);
    assert_eq!(
        stored["team"]["roles"]["3"]["equipments"]["evlItem_1"]["level"],
        1
    );
    assert_eq!(stored["team"]["roles"]["3"]["star"], 2);
    assert_eq!(stored["skillPoint"], 9);
    assert_eq!(
        db.query_row(
            "SELECT value FROM task_counters WHERE name='dailyUpgradeSkillTimes'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert!(stored["bag"]["items"].get("15").is_none());
    assert_eq!(stored["bag"]["items"]["10"]["skillInfo"], rolled);
    assert_eq!(stored["bag"]["items"]["11"]["count"], 80);
    assert_eq!(stored["team"]["roles"]["3"]["kindId"], 100102);
    assert_eq!(stored["bag"]["items"]["7"]["count"], 100);
    assert_eq!(stored["bag"]["items"]["8"]["level"], 2);
    assert_eq!(stored["bag"]["items"]["9"]["count"], 100);
    assert_eq!(
        db.query_row(
            "SELECT value FROM task_counters WHERE name='dailyAddShipExpTimes'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(stored["honourReceivedMap"]["1"], true);
    assert!(stored["bag"]["items"].get("4").is_some());
    assert_eq!(stored["actionPoint"], 240);
    assert_eq!(stored["isHideEqpt"], true);
    assert_eq!(stored["team"]["roles"]["2"]["soulLevelMap"]["1"], 1);
    assert!(!stored["privateRoleInvestments"]["2"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(stored["bag"]["items"].get("12").is_none());
    assert_eq!(stored["bag"]["items"]["13"]["count"], 20);
    assert_eq!(stored["bag"]["items"]["14"]["count"], 18);
    assert_eq!(stored["gem"], 1600);
    assert_eq!(stored["endless"]["fruitMapBuyTimes"], 1);
    assert_eq!(
        stored["endless"]["pursuitTeamMap"]["401"]["teamIndexs"],
        json!([2])
    );
    assert_eq!(stored["costGem"], 3400);
    assert_eq!(stored["team"]["roles"]["2"]["awakeLevel"], 1);
    assert_eq!(stored["bag"]["items"]["18"]["count"], 10);
    assert!(stored["bag"]["items"]
        .as_object()
        .unwrap()
        .values()
        .any(|v| v["kindId"] == 70101 && v["star"] == 2));
    assert_eq!(stored["bag"]["items"]["6"]["count"], 80);
    assert_eq!(
        db.query_row(
            "SELECT sum(amount) FROM event_metrics WHERE metric='gem_spent'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        3400
    );
    assert!(stored["bag"]["items"].get("2").is_none());
    assert_eq!(stored["task"]["receivedPointMap"]["daily"]["30"], true);
    assert!(stored["atime"].as_i64().unwrap() > 0);
    assert!(stored["extra"].get("chat").is_none());
    assert!(stored["bag"]["items"].get("1").is_none());
    assert!(!stored["bag"]["items"].as_object().unwrap().is_empty());
    assert_eq!(
        db.query_row("SELECT count(*) FROM audit", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        37
    );
    let recipient: String = db
        .query_row("SELECT data FROM players WHERE id=2", [], |r| r.get(0))
        .unwrap();
    let recipient: Value = serde_json::from_str(&recipient).unwrap();
    assert_eq!(recipient["extra"]["mails"][0]["body"], "Xin chào");
    assert_eq!(recipient["extra"]["mails"][0]["senderId"], 1);
    assert_eq!(stored["extra"]["mails"], json!([]));
    assert_eq!(stored["privateOnlineSeconds"], 10);
    assert!(stored["privateLocalBoosts"].get("4").is_none());
    assert_eq!(stored["adViewTimeMap"]["4"].as_array().unwrap().len(), 1);
    assert_eq!(
        db.query_row("SELECT value FROM task_counters", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    ws.send(Message::Binary(
        request(47, "logic.endlessHandler.skip", json!({})).into(),
    ))
    .await
    .unwrap();
    let swept = recv(&mut ws).await;
    assert_eq!(swept["code"], 200);
    assert_eq!(swept["_temp"]["entityCountMap"]["102"], 150);
    let updated: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let updated: Value = serde_json::from_str(&updated).unwrap();
    assert_eq!(updated["vip"]["endlessSkipTimes"], 1);
    assert_eq!(updated["gem"], 1750);
    assert_eq!(
        db.query_row(
            "SELECT value FROM task_counters WHERE name='dailyEndlessSkipTimes'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    ws.send(Message::Binary(
        request(
            48,
            "logic.smapHandler.receiveBmapAward",
            json!({"bmapId":101,"star":14}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let chest = recv(&mut ws).await;
    assert_eq!(chest["code"], 200);
    assert_eq!(chest["_temp"]["entityCountMap"]["1"], 10000);
    ws.send(Message::Binary(
        request(
            49,
            "logic.smapHandler.receiveBmapAward",
            json!({"bmapId":101,"star":14}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let saved: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["bmapBoxReceivedMap"]["101"]["14"], true);
    ws.send(Message::Binary(
        request(
            50,
            "logic.smapHandler.resetSmapTimes",
            json!({"smapId":10102,"isAd":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    let saved: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["smapTimesMap"]["1"]["101"]["10102"], 0);
    assert!(saved["privateLocalBoosts"].get("1").is_none());
    ws.send(Message::Binary(
        request(
            51,
            "logic.smapHandler.skip",
            json!({"smapId":10102,"times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let skip = recv(&mut ws).await;
    assert_eq!(skip["code"], 200);
    assert_eq!(
        skip["_temp"]["entityCountMapList"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let saved: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["smapTimesMap"]["1"]["101"]["10102"], 1);
    assert_eq!(saved["gem"], 1749);
    assert_eq!(
        db.query_row(
            "SELECT value FROM task_counters WHERE name='dailyMapType1Times'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT sum(amount) FROM event_metrics WHERE metric='adventure_wins'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    ws.send(Message::Binary(
        request(
            52,
            "logic.smapHandler.beginSmap",
            json!({"smapId":10102,"teamIndexs":[2]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let first = recv(&mut ws).await;
    assert_eq!(first["code"], 200);
    let seed = first["_temp"]["seed"].clone();
    ws.send(Message::Binary(
        request(
            53,
            "logic.smapHandler.beginSmap",
            json!({"smapId":10102,"teamIndexs":[2]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let repeat = recv(&mut ws).await;
    assert_eq!(repeat["code"], 200);
    assert_eq!(repeat["_temp"]["seed"], seed);
    let data: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let data: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(data["smapTimesMap"]["1"]["101"]["10102"], 2);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM audit WHERE action='begin_smap'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    ws.send(Message::Binary(
        request(
            54,
            "logic.smapHandler.endSmap",
            json!({"teamIndexs":[2],"seed":seed,"tickNumber":20,"star":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row("SELECT count(*) FROM adventure_runs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    ws.send(Message::Binary(
        request(
            55,
            "logic.smapHandler.endSmap",
            json!({"teamIndexs":[2],"seed":seed,"tickNumber":20,"star":0}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let loss = recv(&mut ws).await;
    assert_eq!(loss["code"], 200);
    assert_eq!(loss["_temp"]["entityCountMap"], json!({}));
    assert_eq!(
        db.query_row("SELECT count(*) FROM adventure_runs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    ws.send(Message::Binary(
        request(
            56,
            "logic.smapHandler.endSmap",
            json!({"teamIndexs":[2],"seed":seed,"tickNumber":20,"star":0}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    // Entry grants the daily and active-pass vouchers only once per day.
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let before_vouchers: i64 = p["bag"]["items"]
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v["kindId"] == 1)
        .map(|v| v["count"].as_i64().unwrap())
        .sum();
    p.as_object_mut().unwrap().remove("privateDailyVoucherDay");
    p.as_object_mut().unwrap().remove("privateVoucherPassDay");
    p["privateVoucherPassUntil"] = json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 86_400
    );
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    for id in [103, 104] {
        ws.send(Message::Binary(
            request(id, "connector.playerHandler.entry", json!({"playerId":1})).into(),
        ))
        .await
        .unwrap();
        assert_eq!(recv(&mut ws).await["code"], 200);
    }
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let p: Value = serde_json::from_str(&raw).unwrap();
    let vouchers: i64 = p["bag"]["items"]
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v["kindId"] == 1)
        .map(|v| v["count"].as_i64().unwrap())
        .sum();
    assert_eq!(vouchers, before_vouchers + 50_000);
    // Test code redemption and pass activation after resetting today's pass marker.
    let mut p = p;
    p["privateVoucherPassUntil"] = json!(0);
    p.as_object_mut().unwrap().remove("privateVoucherPassDay");
    let previous_gem = p["gem"].as_i64().unwrap();
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    db.execute(
        "INSERT INTO giftcodes VALUES('PASS_TEST',50,4102444800,1)",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ops_records VALUES('giftcode:PASS_TEST',?1,1,0)",
        [
            json!({"enabled":true,"rewards":[{"entityId":121,"count":2,"extra":{}}],"passDays":30})
                .to_string(),
        ],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            105,
            "logic.playerHandler.useGiftCode",
            json!({"giftCode":"PASS_TEST"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let gift = recv(&mut ws).await;
    assert_eq!(gift["code"], 200);
    assert_eq!(gift["gem"], previous_gem + 50);
    assert_eq!(gift["_temp"]["entityCountMap"]["1"], 30_000);
    assert_eq!(gift["_temp"]["entityCountMap"]["121"], 2);
    ws.send(Message::Binary(
        request(
            106,
            "logic.playerHandler.useGiftCode",
            json!({"giftCode":"PASS_TEST"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM redemptions WHERE code='PASS_TEST'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    db.execute(
        "INSERT INTO giftcodes VALUES('BROKEN_TEST',50,4102444800,1)",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ops_records VALUES('giftcode:BROKEN_TEST',?1,1,0)",
        [
            json!({"enabled":true,"rewards":[{"entityId":999999999,"count":1,"extra":{}}]})
                .to_string(),
        ],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            107,
            "logic.playerHandler.useGiftCode",
            json!({"giftCode":"BROKEN_TEST"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM redemptions WHERE code='BROKEN_TEST'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(saved["gem"], previous_gem + 50);
    assert!(
        saved["privateVoucherPassUntil"].as_f64().unwrap()
            > std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs() as f64
    );
    // First rename is free, later changes cost gems, and Unicode collisions are rejected.
    let mut p = saved;
    p["userName"] = p["name"].clone();
    p.as_object_mut().unwrap().remove("privateRenameCount");
    let gem = p["gem"].as_i64().unwrap();
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let other_raw: String = db
        .query_row("SELECT data FROM players WHERE id=2", [], |r| r.get(0))
        .unwrap();
    let mut other: Value = serde_json::from_str(&other_raw).unwrap();
    other["name"] = json!("Straße");
    db.execute("UPDATE players SET data=?1 WHERE id=2", [other.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(108, "logic.playerHandler.rename", json!({"name":"STRASSE"})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            109,
            "logic.playerHandler.rename",
            json!({"name":"😀😀😀😀😀😀"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            110,
            "logic.playerHandler.rename",
            json!({"name":"  Rồng 1  "}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let renamed = recv(&mut ws).await;
    assert_eq!(renamed["name"], "Rồng 1");
    assert_eq!(renamed["gem"], gem);
    ws.send(Message::Binary(
        request(111, "logic.playerHandler.rename", json!({"name":"Rồng 1"})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["gem"], gem);
    ws.send(Message::Binary(
        request(112, "logic.playerHandler.rename", json!({"name":"Rồng 2"})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["gem"], gem - 100);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(saved["name"], "Rồng 2");
    assert_eq!(saved["privateRenameCount"], 2);
    // Daily activity claim: web-configured prizes, mixed-batch rollback, and repeat protection.
    let mut cfg = json!({"enabled":true,"rewards":[[{"entityId":121,"count":3,"extra":{}}],[{"entityId":121,"count":1,"extra":{}}]],"tierNeeds":[{"taskActivePoint":0},{"taskActivePoint":0},{"taskActivePoint":90},{"taskActivePoint":100},{"taskActivePoint":100}]});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:task_active',?1,1,0)",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            113,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active","unknown"],"rewardIdxs":[0,0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row("SELECT count(*) FROM activity_claims", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    ws.send(Message::Binary(
        request(
            114,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active","task_active"],"rewardIdxs":[0,0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    cfg["rewards"][1] = json!([{"entityId":999999999,"count":1,"extra":{}}]);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:task_active'",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            118,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active","task_active"],"rewardIdxs":[0,1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row("SELECT count(*) FROM activity_claims", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    cfg["rewards"][1] = json!([{"entityId":121,"count":1,"extra":{}}]);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:task_active'",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            115,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let reward = recv(&mut ws).await;
    assert_eq!(reward["code"], 200);
    assert_eq!(reward["_temp"]["entityCountMap"]["121"], 3);
    assert_eq!(
        reward["activity"]["map"]["task_active"]["rewards"][0]["status"],
        3
    );
    ws.send(Message::Binary(
        request(
            116,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    // A failed mixed batch must roll back the offer before it can be claimed again.
    ws.send(Message::Binary(request(128, "logic.playerHandler.receiveActivityAward", json!({"activityNames":["privateOfferShop_auto_x7_daily_saiyan","task_active"],"rewardIdxs":[0,4]})).into())).await.unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(request(129, "logic.playerHandler.receiveActivityAward", json!({"activityNames":["privateOfferShop_auto_x7_daily_saiyan","task_active"],"rewardIdxs":[0,1]})).into())).await.unwrap();
    let mixed = recv(&mut ws).await;
    assert_eq!(mixed["code"], 200);
    assert_eq!(mixed["_temp"]["entityCountMap"]["102"], 50);
    assert_eq!(mixed["_temp"]["entityCountMap"]["121"], 1);
    cfg["enabled"] = json!(false);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:task_active'",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            117,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["task_active"],"rewardIdxs":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row("SELECT count(*) FROM activity_claims", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    // Recurring rewards use their own one-hour cooldown and a per-claim token.
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["buyGoodsTimesMap"]["1"] = json!(1);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            119,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let recurring = recv(&mut ws).await;
    assert_eq!(recurring["code"], 200);
    assert_eq!(recurring["_temp"]["entityCountMap"]["101"], 10_000);
    assert_eq!(
        recurring["activity"]["map"]["endless_reward"]["rewards"][0]["status"],
        1
    );
    ws.send(Message::Binary(
        request(
            120,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(199, "logic.playerHandler.topUpGoodsList", json!({})).into(),
    ))
    .await
    .unwrap();
    let goods = recv(&mut ws).await;
    assert_eq!(goods["code"], 200);
    assert_eq!(goods["_temp"]["privateLocalPurchase"], true);
    assert!(goods["extra"]["goodsList"].is_object());
    assert!(goods["extra"]["goodsList"]["1"].is_object());
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let first = p["privateActivities"]["daily"]["repeat"]["0"]
        .as_i64()
        .unwrap();
    assert!(
        first
            > std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64
    );
    p["privateActivities"]["daily"]["repeat"]["0"] = json!(1);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            121,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM activity_claims WHERE name='endless_reward'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    ws.send(Message::Binary(
        request(
            122,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["buyGoodsTimesMap"]["2"] = json!(1);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let mut repeat_cfg =
        json!({"enabled":false,"rewards":[[],[{"entityId":121,"count":2,"extra":{}}]]});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:endless_reward',?1,1,0)",
        [repeat_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            123,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    repeat_cfg["enabled"] = json!(true);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:endless_reward'",
        [repeat_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            124,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["endless_reward"],"rewardIdxs":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let configured = recv(&mut ws).await;
    assert_eq!(configured["code"], 200);
    assert_eq!(configured["_temp"]["entityCountMap"]["121"], 2);
    ws.send(Message::Binary(
        request(
            125,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let refreshed = recv(&mut ws).await;
    assert_eq!(refreshed["code"], 200);
    assert_eq!(
        refreshed["activity"]["map"]["endless_reward"]["rewards"][1]["status"],
        1
    );
    assert_eq!(
        refreshed["activity"]["map"]["endless_reward"]["rewards"][1]["dropListDesc"],
        "121x2"
    );
    // Weekly login claims retain separate standard and advanced milestones.
    let mut login_cfg = json!({"enabled":true,"rewards":[[{"entityId":121,"count":5,"extra":{}}],[],[],[],[],[],[],[{"entityId":121,"count":2,"extra":{}}]]});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:privateLogin',?1,1,0)",
        [login_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            57,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateLogin","privateLogin"],"rewardIdxs":[0,1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM activity_claims WHERE name='privateLogin'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    ws.send(Message::Binary(
        request(
            58,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateLogin","privateLogin"],"rewardIdxs":[0,7]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let login = recv(&mut ws).await;
    assert_eq!(login["code"], 200);
    assert_eq!(login["_temp"]["entityCountMap"]["121"], 7);
    assert_eq!(
        login["activity"]["map"]["privateLogin"]["rewards"][0]["status"],
        3
    );
    assert_eq!(
        login["activity"]["map"]["privateLogin"]["rewards"][7]["status"],
        3
    );
    ws.send(Message::Binary(
        request(
            59,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateLogin"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    login_cfg["enabled"] = json!(false);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:privateLogin'",
        [login_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            60,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let hidden = recv(&mut ws).await;
    assert!(hidden["activity"]["map"].get("privateLogin").is_none());
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM activity_claims WHERE name='privateLogin'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["vip"]["level"] = json!(5);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let vip_cfg = json!({"enabled":true,"rewards":[[{"entityId":121,"count":4,"extra":{}}]],"extraTiers":[{"needMap":{"vipLevel":5},"items":[{"entityId":121,"count":6,"extra":{}}]}]});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:upgradeVip',?1,1,0)",
        [vip_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            61,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["upgradeVip","upgradeVip"],"rewardIdxs":[0,16]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let vip = recv(&mut ws).await;
    assert_eq!(vip["code"], 200);
    assert_eq!(vip["_temp"]["entityCountMap"]["121"], 10);
    assert_eq!(
        vip["activity"]["map"]["upgradeVip"]["rewards"][16]["status"],
        3
    );
    ws.send(Message::Binary(
        request(
            62,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["upgradeVip"],"rewardIdxs":[16]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM activity_claims WHERE name='upgradeVip' AND period='lifetime'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    // Dreamland milestones and card rewards honor configured items and windows.
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["privateActivities"]["weekly"]["dreamTimes"] = json!(5);
    p["monthCardExpire"] = json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 86_400_000
    );
    p["extra"]["goodsList"] = json!({"902":{"kindId":902}});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let quest_cfg = json!({"enabled":true,"extraTiers":[{"needMap":{"dreamRollTimes":5},"items":[{"entityId":121,"count":3,"extra":{}}]}]});
    let card_cfg = json!({"enabled":true,"rewards":[[{"entityId":102,"count":77,"extra":{}}]]});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:dreamRollQuest',?1,1,0)",
        [quest_cfg.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ops_records VALUES('activity:buyCard7day',?1,1,0)",
        [card_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(request(63,"logic.playerHandler.receiveActivityAward",json!({"activityNames":["dreamRollQuest","dreamRollQuest","buyCard7day"],"rewardIdxs":[0,3,0]})).into())).await.unwrap();
    let awards = recv(&mut ws).await;
    assert_eq!(awards["code"], 200);
    assert_eq!(awards["_temp"]["entityCountMap"]["93"], 50);
    assert_eq!(awards["_temp"]["entityCountMap"]["121"], 3);
    assert_eq!(awards["_temp"]["entityCountMap"]["102"], 77);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let p: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(p["extra"]["goodsList"]["902"]["dailyGem"], 77);
    ws.send(Message::Binary(
        request(
            64,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["buyCard7day"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    db.execute(
        "INSERT INTO ops_records VALUES('activity:dream',?1,1,0) ON CONFLICT(key) DO UPDATE SET data=excluded.data",
        [json!({"enabled":false}).to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            65,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let closed = recv(&mut ws).await;
    assert!(closed["activity"]["map"].get("dreamRollQuest").is_none());
    // Save-gem and selectable rewards are single-use and use configured choices.
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["gem"] = json!(5000);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let select_cfg = json!({"enabled":true,"options":{"choices":[[{"entityId":121,"count":1,"extra":{}}],[{"entityId":121,"count":2,"extra":{}}],[{"entityId":121,"count":4,"extra":{}}]]}});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:privateSelect',?1,1,0)",
        [select_cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            66,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["saveGemUpgradeLevel"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            67,
            "logic.playerHandler.activitySaveGem",
            json!({"activityName":"saveGemUpgradeLevel"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let saved = recv(&mut ws).await;
    assert_eq!(saved["code"], 200);
    assert_eq!(saved["gem"], 4000);
    ws.send(Message::Binary(
        request(
            68,
            "logic.playerHandler.activitySaveGem",
            json!({"activityName":"saveGemUpgradeLevel"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(request(69,"logic.playerHandler.receiveActivityAward",json!({"activityNames":["saveGemUpgradeLevel","saveGemUpgradeLevelFree"],"rewardIdxs":[0,0]})).into())).await.unwrap();
    let rewards = recv(&mut ws).await;
    assert_eq!(rewards["code"], 200);
    assert_eq!(rewards["_temp"]["entityCountMap"]["102"], 600);
    assert_eq!(rewards["_temp"]["entityCountMap"]["119"], 1);
    ws.send(Message::Binary(
        request(
            70,
            "logic.playerHandler.activitySelectDropList",
            json!({"activityName":"privateSelect","selectDropIdxs":[2]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            71,
            "logic.playerHandler.activitySelectDropList",
            json!({"activityName":"privateSelect","selectDropIdxs":[1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            72,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateSelect"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let choice = recv(&mut ws).await;
    assert_eq!(choice["code"], 200);
    assert_eq!(choice["_temp"]["entityCountMap"]["121"], 4);
    ws.send(Message::Binary(
        request(
            73,
            "logic.playerHandler.updateFreeActivity",
            json!({"activityName":"saveGemUpgradeLevelFree"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        recv(&mut ws).await["activity"]["map"]["saveGemUpgradeLevelFree"]["rewards"][0]["status"],
        3
    );
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["gem"] = json!(500);
    p["task"]["dailyActivePoint"] = json!(40);
    p["privateActivities"]["daily"]["filled"] = json!(0);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    cfg["enabled"] = json!(true);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:task_active'",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            74,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"task_active","oneCostGem":3}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            75,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"task_active","oneCostGem":2}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let filled = recv(&mut ws).await;
    assert_eq!(filled["code"], 200);
    assert_eq!(filled["gem"], 380);
    assert_eq!(
        filled["activity"]["map"]["task_active"]["reachMap"]["taskActivePoint"],
        100
    );
    ws.send(Message::Binary(
        request(
            76,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"task_active"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let p: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(p["gem"], 380);
    // Private exchange uses web prices and weekly limits, including multi-item costs.
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let mut idx = p["bag"]["lastIdx"].as_i64().unwrap();
    for kind in [121, 125, 145, 151] {
        idx += 1;
        p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":kind,"count":100});
    }
    p["bag"]["lastIdx"] = json!(idx);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let edits = json!({"privateTicketExchange":{"enabled":true,"list":[{"id":90001,"needDesc":"121x7","getDesc":"119x2","maxBuyTimes":1}]},"privateResourceExchange":{"enabled":true,"list":[{"id":90150,"needDesc":"125x1,145x1,151x1","getDesc":"2x1000","maxBuyTimes":1}]}});
    db.execute(
        "INSERT INTO ops_records VALUES('economy:exchanges',?1,1,0)",
        [edits.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(77, "logic.playerHandler.exchange2Buy", json!({"id":90001})).into(),
    ))
    .await
    .unwrap();
    let exchange = recv(&mut ws).await;
    assert_eq!(exchange["code"], 200);
    assert_eq!(exchange["_temp"]["entityCountMap"]["119"], 2);
    assert_eq!(exchange["_temp"]["privateLocalPurchase"], true);
    let offer = exchange["activity"]["exchange2"]["list"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == 90001)
        .unwrap();
    assert_eq!(offer["needDesc"], "121x7");
    assert_eq!(offer["buyTimes"], 1);
    ws.send(Message::Binary(
        request(78, "logic.playerHandler.exchange2Buy", json!({"id":90001})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(79, "logic.playerHandler.exchange2Buy", json!({"id":90150})).into(),
    ))
    .await
    .unwrap();
    let exchange = recv(&mut ws).await;
    assert_eq!(exchange["code"], 200);
    assert_eq!(exchange["_temp"]["entityCountMap"]["2"], 1000);
    ws.send(Message::Binary(
        request(80, "logic.playerHandler.exchange2Buy", json!({"id":90150})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    // Base packages and cards use server-owned prices and the regular voucher only.
    let edits = json!({"1":{"cost":100,"point":25,"limit":1,"rewards":"119x3"},"2":{"cost":80,"point":40,"limit":2,"rewards":"120x2"}});
    db.execute(
        "INSERT INTO ops_records VALUES('economy:goods',?1,1,0)",
        [edits.to_string()],
    )
    .unwrap();
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    p["gem"] = json!(1000);
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            81,
            "logic.playerHandler.buyGemGoods",
            json!({"id":1,"costGem":99}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            82,
            "logic.playerHandler.buyGemGoods",
            json!({"id":1,"costGem":100}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let bought = recv(&mut ws).await;
    assert_eq!(bought["code"], 200);
    assert_eq!(bought["gem"], 900);
    assert_eq!(bought["_temp"]["entityCountMap"]["119"], 3);
    assert_eq!(bought["extra"]["goodsList"]["1"]["privateCostGem"], 100);
    ws.send(Message::Binary(
        request(
            83,
            "logic.playerHandler.buyGemGoods",
            json!({"id":1,"costGem":100}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            84,
            "logic.playerHandler.costTopUpPoint2",
            json!({"goodsId":2}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            85,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":2}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let bought = recv(&mut ws).await;
    assert_eq!(bought["code"], 200);
    assert_eq!(bought["_temp"]["entityCountMap"]["120"], 2);
    ws.send(Message::Binary(
        request(
            86,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":901}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    assert_eq!(
        db.query_row(
            "SELECT sum(amount) FROM event_metrics WHERE metric='voucher_spent'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        215
    );
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    assert!(
        p["weekCardExpire"].as_i64().unwrap()
            > std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64
    );
    p["extra"]["goodsList"]["3"]["spBannerId"] = json!("unported");
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            87,
            "logic.playerHandler.buyGemGoods",
            json!({"id":3,"costGem":200}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    // Recruitment ticket shops open automatically with the matching event.
    ws.send(Message::Binary(
        request(
            88,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateOfferShop_auto_x7_daily_black"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let free = recv(&mut ws).await;
    assert_eq!(free["code"], 200);
    assert_eq!(free["_temp"]["entityCountMap"]["102"], 50);
    ws.send(Message::Binary(
        request(
            89,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["privateOfferShop_auto_x7_daily_black"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            126,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":1499999801}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let ticket = recv(&mut ws).await;
    assert_eq!(ticket["code"], 200);
    assert_eq!(ticket["_temp"]["entityCountMap"]["91"], 2);
    assert_eq!(
        ticket["activity"]["map"]["privateOfferShop_auto_x7_daily_black"]["rewards"][1]["buyTimes"],
        1
    );
    ws.send(Message::Binary(
        request(
            127,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":1499999801}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let mut event = json!({"id":"custom-test","name":"Quà thử","enabled":true,"showIcon":true,"showLobby":true,"iconOrder":4,"iconImage":"132","start":0,"end":4102444800i64,"repeat":"none","minLevel":1,"requirement":{"metric":"player_level","target":1},"rewards":[{"entityId":102,"count":7,"extra":{}}],"extraTiers":[{"target":1,"rewards":[{"entityId":121,"count":2,"extra":{}}]}]});
    db.execute(
        "INSERT INTO events VALUES(?1,?2)",
        ["custom-test", &event.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            130,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let shown = recv(&mut ws).await;
    assert_eq!(
        shown["activity"]["map"]["custom-test"]["rewards"][0]["status"],
        2
    );
    assert_eq!(shown["activity"]["privateIcon"]["custom-test"], 1);
    assert_eq!(
        shown["activity"]["privateLobbyEvents"]["custom-test"],
        json!({"name":"Quà thử","image":"132","order":5})
    );
    ws.send(Message::Binary(
        request(
            131,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["custom-test","unknown"],"rewardIdxs":[0,0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        db.query_row("SELECT count(*) FROM event_claims", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    ws.send(Message::Binary(
        request(
            132,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["custom-test","custom-test"],"rewardIdxs":[0,1]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let claimed = recv(&mut ws).await;
    assert_eq!(claimed["code"], 200);
    assert_eq!(claimed["_temp"]["entityCountMap"]["102"], 7);
    assert_eq!(claimed["_temp"]["entityCountMap"]["121"], 2);
    assert_eq!(
        claimed["activity"]["map"]["custom-test"]["rewards"][1]["status"],
        3
    );
    ws.send(Message::Binary(
        request(
            133,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["custom-test"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    event["showIcon"] = json!(false);
    db.execute(
        "UPDATE events SET data=?1 WHERE id='custom-test'",
        [event.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            134,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let hidden = recv(&mut ws).await;
    assert_eq!(hidden["activity"]["privateIcon"]["custom-test"], 2);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert!(saved["activity"]["privateLobbyEvents"]
        .get("custom-test")
        .is_none());
    let mut saved = saved;
    let idx = saved["bag"]["lastIdx"].as_i64().unwrap() + 1;
    saved["bag"]["lastIdx"] = json!(idx);
    saved["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":61003,"count":1});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [saved.to_string()])
        .unwrap();
    let config = json!({"enabled":true,"options":{"scores":[1],"boxes":[[{"entityId":61002,"count":3,"extra":{}}]],"pool":[{"entityId":61001,"count":2,"extra":{},"weight":1}]}});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:scorePointStarSign',?1,1,0)",
        [config.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            135,
            "logic.playerHandler.scorePoint",
            json!({"activityName":"scorePointStarSign","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let draw = recv(&mut ws).await;
    assert_eq!(draw["code"], 200);
    assert_eq!(draw["_temp"]["entityCountMap"]["61001"], 2);
    assert_eq!(
        draw["activity"]["scorePointInfoMap"]["scorePointStarSign"]["score"],
        1
    );
    ws.send(Message::Binary(
        request(
            136,
            "logic.playerHandler.receiveScorePointBoxReward",
            json!({"activityName":"scorePointStarSign","score":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let chest = recv(&mut ws).await;
    assert_eq!(chest["code"], 200);
    assert_eq!(chest["_temp"]["entityCountMap"]["61002"], 3);
    ws.send(Message::Binary(
        request(
            137,
            "logic.playerHandler.receiveScorePointBoxReward",
            json!({"activityName":"scorePointStarSign","score":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            138,
            "logic.playerHandler.scorePoint",
            json!({"activityName":"scorePointStarSign","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    for ticket in [91, 92] {
        let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
        p["bag"]["lastIdx"] = json!(idx);
        p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":ticket,"count":1});
    }
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let config = json!({"enabled":true,"options":{"scores":[10],"boxes":[[{"entityId":61002,"count":3,"extra":{}}]],"pool":[{"entityId":61001,"count":2,"extra":{},"weight":1}]}});
    for event in ["scorePoint2", "scorePoint3"] {
        db.execute(
            "INSERT INTO ops_records VALUES(?1,?2,1,0)",
            [format!("activity:{event}"), config.to_string()],
        )
        .unwrap();
    }
    for (event, draw_id, chest_id, repeat_id) in [
        ("scorePoint2", 139, 140, 141),
        ("scorePoint3", 142, 143, 144),
    ] {
        ws.send(Message::Binary(
            request(
                draw_id,
                "logic.playerHandler.scorePoint",
                json!({"activityName":event,"times":1}),
            )
            .into(),
        ))
        .await
        .unwrap();
        let draw = recv(&mut ws).await;
        assert_eq!(draw["code"], 200);
        assert_eq!(draw["_temp"]["entityCountMap"]["61001"], 2);
        assert_eq!(draw["activity"]["scorePointInfoMap"][event]["score"], 10);
        assert_eq!(
            db.query_row(
                "SELECT score FROM recruit_scores WHERE name=?1 AND player=1",
                [event],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            10
        );
        ws.send(Message::Binary(
            request(
                chest_id,
                "logic.playerHandler.receiveScorePointBoxReward",
                json!({"activityName":event,"score":10}),
            )
            .into(),
        ))
        .await
        .unwrap();
        let chest = recv(&mut ws).await;
        assert_eq!(chest["code"], 200);
        assert_eq!(chest["_temp"]["entityCountMap"]["61002"], 3);
        ws.send(Message::Binary(
            request(
                repeat_id,
                "logic.playerHandler.receiveScorePointBoxReward",
                json!({"activityName":event,"score":10}),
            )
            .into(),
        ))
        .await
        .unwrap();
        assert_eq!(recv(&mut ws).await["code"], 500);
    }
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
    p["bag"]["lastIdx"] = json!(idx);
    p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":91,"count":1});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    let mut invalid = config;
    invalid["options"]["pool"][0]["entityId"] = json!(99999999);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:scorePoint2'",
        [invalid.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            145,
            "logic.playerHandler.scorePoint",
            json!({"activityName":"scorePoint2","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let after: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(after["bag"]["items"][idx.to_string()]["count"], 1);
    assert_eq!(
        after["privateActivities"]["weekly"]["score"]["scorePoint2"],
        10
    );
    assert_eq!(
        db.query_row(
            "SELECT score FROM recruit_scores WHERE name='scorePoint2' AND player=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        10
    );
    let mut p = after;
    let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
    p["bag"]["lastIdx"] = json!(idx);
    p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":90,"count":1});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    db.execute(
        "INSERT INTO ops_records VALUES('wheel-prizes',?1,1,0)",
        [json!(vec![vec![61001, 2, 1]; 8]).to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            146,
            "logic.playerHandler.scorePoint",
            json!({"activityName":"scorePoint1","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let draw = recv(&mut ws).await;
    assert_eq!(draw["code"], 200);
    assert_eq!(draw["_temp"]["entityCountMap"]["61001"], 2);
    let panel = &draw["activity"]["scorePointInfoMap"]["scorePoint1"];
    assert_eq!(panel["score"], 10);
    assert_eq!(panel["activityItem"]["costMoneyId"], 90);
    assert_eq!(
        panel["activityItem"]["rdDropListDesc"],
        vec!["61001x2_W1"; 8].join(",")
    );
    assert_eq!(
        db.query_row(
            "SELECT score FROM recruit_scores WHERE name='scorePoint1' AND player=1",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        10
    );
    ws.send(Message::Binary(
        request(
            147,
            "logic.playerHandler.receiveScorePointBoxReward",
            json!({"activityName":"scorePoint1","score":10}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let chest = recv(&mut ws).await;
    assert_eq!(chest["code"], 200);
    assert_eq!(chest["_temp"]["entityCountMap"]["113"], 2);
    ws.send(Message::Binary(
        request(
            148,
            "logic.playerHandler.receiveScorePointBoxReward",
            json!({"activityName":"scorePoint1","score":10}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let mut cfg = json!({"enabled":true,"start":now_ms/1000-100,"end":now_ms/1000+3600,"repeat":"none","options":{"linkDiceShop":true,"rotation":{"enabled":false},"tiles":[[{"entityId":61001,"count":2,"extra":{}}],[{"entityId":61001,"count":2,"extra":{}}],[{"entityId":61001,"count":2,"extra":{}}],[{"entityId":61001,"count":2,"extra":{}}]],"lap":[{"entityId":93,"count":100,"extra":{}}],"board":{}}});
    db.execute(
        "INSERT INTO ops_records VALUES('activity:dream',?1,1,0) ON CONFLICT(key) DO UPDATE SET data=excluded.data",
        [cfg.to_string()],
    )
    .unwrap();
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
    p["bag"]["lastIdx"] = json!(idx);
    p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":95,"count":2});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(149, "logic.playerHandler.dreamRoll", json!({"diyPoint":1})).into(),
    ))
    .await
    .unwrap();
    let rolled = recv(&mut ws).await;
    assert_eq!(rolled["code"], 200);
    assert_eq!(rolled["_temp"]["authoritativePos"], 1);
    assert_eq!(rolled["_temp"]["entityCountMap"]["61001"], 2);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        saved["privateActivities"]["managedDream"]["dream"]["curPos"],
        1
    );
    assert_eq!(saved["privateActivities"]["managedDream"]["times"], 1);
    assert_eq!(
        saved["activity"]["dream"]["activityItem"]["rewardMap"]["1"],
        "61001x2"
    );
    assert_eq!(
        saved["activity"]["dream"]["activityItem"]["rewardMap"]
            .as_object()
            .unwrap()
            .len(),
        58
    );
    assert_eq!(
        saved["activity"]["map"]["dreamRollQuest"]["privateClaimPeriod"],
        format!("dream:{}", now_ms / 1000 - 100)
    );
    let before = saved["bag"]["items"].clone();
    ws.send(Message::Binary(
        request(150, "logic.playerHandler.dreamRoll", json!({"diyPoint":7})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let after: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(after["bag"]["items"], before);
    assert_eq!(
        after["privateActivities"]["managedDream"]["dream"]["curPos"],
        1
    );
    ws.send(Message::Binary(
        request(
            151,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let refreshed = recv(&mut ws).await;
    assert_eq!(refreshed["code"], 200);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let refreshed: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        refreshed["privateActivities"]["weekly"]["dream"]["curPos"],
        1
    );
    let shop = &refreshed["activity"]["map"]["privateDreamDiceShop"];
    assert_eq!(shop["isDream"], true);
    assert_eq!(shop["start_time"], (now_ms / 1000 - 100) * 1000);
    assert_eq!(shop["rewards"][0]["dropListDesc"], "94x1");
    assert_eq!(shop["rewards"][0]["needMap"]["buyGoods_5"], 1);
    ws.send(Message::Binary(
        request(
            152,
            "logic.playerHandler.buyGemGoods",
            json!({"id":5,"costGem":50}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let bought = recv(&mut ws).await;
    assert_eq!(bought["code"], 200);
    assert_eq!(bought["_temp"]["entityCountMap"]["94"], 1);
    assert_eq!(
        bought["activity"]["map"]["privateDreamDiceShop"]["rewards"][0]["buyTimes"],
        1
    );
    cfg["enabled"] = json!(false);
    db.execute(
        "UPDATE ops_records SET data=?1 WHERE key='activity:dream'",
        [cfg.to_string()],
    )
    .unwrap();
    ws.send(Message::Binary(
        request(
            153,
            "logic.playerHandler.updateRepeatReceiveActivityTime",
            json!({}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let closed = recv(&mut ws).await;
    assert_eq!(closed["code"], 200);
    assert!(closed["activity"]["map"]
        .get("privateDreamDiceShop")
        .is_none());
    ws.send(Message::Binary(
        request(
            154,
            "logic.playerHandler.buyGemGoods",
            json!({"id":5,"costGem":50}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let mut p: Value = serde_json::from_str(&raw).unwrap();
    let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
    p["bag"]["lastIdx"] = json!(idx);
    p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":88,"count":10});
    p["privateLocalBoosts"]["3"] = json!({"day":today,"expires":now_ms+3600000});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            169,
            "logic.playerHandler.rollDial",
            json!({"type":"pay","times":10}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            170,
            "logic.playerHandler.rollDial",
            json!({"type":"luck","times":1,"isAd":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            171,
            "logic.playerHandler.rollDial",
            json!({"type":"luck","times":1,"isAd":true}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let mut seen = std::collections::HashSet::new();
    for id in 160..168 {
        ws.send(Message::Binary(
            request(
                id,
                "logic.playerHandler.rollDial",
                json!({"type":"pay","times":1}),
            )
            .into(),
        ))
        .await
        .unwrap();
        let spun = recv(&mut ws).await;
        assert_eq!(spun["code"], 200);
        assert_eq!(spun["_temp"]["entityCountMap"]["61001"], 2);
        assert!(seen.insert(spun["_temp"]["idx"].as_u64().unwrap()));
    }
    assert_eq!(seen.len(), 8);
    ws.send(Message::Binary(
        request(
            168,
            "logic.playerHandler.rollDial",
            json!({"type":"pay","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let p: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(p["bag"]["items"][idx.to_string()]["count"], 2);
    assert_eq!(p["activity"]["dial"]["payData"]["todayGetFull"], true);
    let banner = json!({"id":"test-sp","name":"SP thử","enabled":true,"start":now_ms/1000-100,"end":now_ms/1000+3600,"roleId":105504,"ticketId":11,"maxLuck":2,"costGem":300,"dailyGemLimit":10,"pool":[{"entityId":105504,"count":1,"extra":{"star":3},"weight":1},{"entityId":61001,"count":1,"extra":{},"weight":99}],"ranking":[],"exchange":{"enabled":true,"moneyId":2,"list":[{"id":44,"entityId":61001,"count":3,"price":1,"maxBuyTimes":1,"extra":{}}]},"offers":[{"costGem":10,"currency":"voucher","limit":1,"rewards":[{"entityId":11,"count":1,"extra":{}}]}],"loginUnlockGem":5,"loginUnlockCurrency":"gem","passUnlockGem":5,"passUnlockCurrency":"voucher","login":[{"target":1,"base":[{"entityId":11,"count":2,"extra":{}}],"advanced":[{"entityId":61001,"count":3,"extra":{}}]}],"pass":[{"target":0,"base":[{"entityId":61002,"count":4,"extra":{}}],"advanced":[{"entityId":61001,"count":5,"extra":{}}]},{"target":10,"base":[{"entityId":61002,"count":4,"extra":{}}],"advanced":[{"entityId":61001,"count":5,"extra":{}}]}],"topup":[{"target":10,"rewards":[{"entityId":11,"count":3,"extra":{}}]}],"heroReward":[{"entityId":601,"count":1,"extra":{}}]});
    db.execute(
        "INSERT INTO ops_records VALUES('sp-banners',?1,1,0)",
        [json!({"banners":[banner]}).to_string()],
    )
    .unwrap();
    db.execute("INSERT OR REPLACE INTO ops_records VALUES('economy:exchanges',?1,1,0)", [json!({"exchange":{"enabled":true,"moneyId":2,"list":[{"id":45001,"entityId":61002,"count":3,"price":1,"maxBuyTimes":1,"extra":{}}]},"exchange4":{"moneyId":2,"list":[{"id":44001,"entityId":61001,"count":3,"price":1,"maxBuyTimes":1,"extra":{}}]},"privateRuins":{"moneyId":2,"exchangeId":2,"titlePricing":{"601":{"price":1,"maxBuyTimes":1}},"list":[{"id":44010,"entityId":61003,"count":3,"price":1,"maxBuyTimes":1,"extra":{}}]}}).to_string()]).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ops_records VALUES('activity:dream',?1,1,0)",
        [
            json!({"enabled":true,"start":now_ms/1000-100,"end":now_ms/1000+3600,"repeat":"none"})
                .to_string(),
        ],
    )
    .unwrap();
    db.execute(
        "DELETE FROM event_metrics WHERE metric='adventure_wins'",
        [],
    )
    .unwrap();
    let mut p = p;
    let idx = p["bag"]["lastIdx"].as_i64().unwrap() + 1;
    p["bag"]["lastIdx"] = json!(idx);
    p["bag"]["items"][idx.to_string()] = json!({"idx":idx,"kindId":11,"count":1});
    let voucher_idx = idx + 1;
    p["bag"]["lastIdx"] = json!(voucher_idx);
    p["bag"]["items"][voucher_idx.to_string()] = json!({"idx":voucher_idx,"kindId":2,"count":20});
    p["privateActivities"]["spCampaigns"] = json!({"test-sp":{"days":[],"luck":1,"times":5,"gemDay":today,"gemTimes":0,"claims":{},"offers":{},"credit":0}});
    db.execute("UPDATE players SET data=?1 WHERE id=1", [p.to_string()])
        .unwrap();
    ws.send(Message::Binary(
        request(
            172,
            "logic.playerHandler.spWish",
            json!({"activityName":"privateSpWish","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let wish = recv(&mut ws).await;
    assert_eq!(wish["code"], 200);
    assert_eq!(wish["_temp"]["dropList"][0]["entityId"], 105504);
    assert_eq!(
        wish["activity"]["map"]["privateSpWish"]["reachMap"]["wishTimes"],
        0
    );
    ws.send(Message::Binary(
        request(
            187,
            "logic.playerHandler.spWishExchangeBuy",
            json!({"id":44}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let exchanged = recv(&mut ws).await;
    assert_eq!(exchanged["code"], 200);
    assert_eq!(exchanged["_temp"]["entityCountMap"]["61001"], 3);
    assert_eq!(exchanged["_temp"]["privateLocalPurchase"], true);
    ws.send(Message::Binary(
        request(
            188,
            "logic.playerHandler.spWishExchangeBuy",
            json!({"id":44}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(191, "logic.playerHandler.exchange4Buy", json!({"id":44001})).into(),
    ))
    .await
    .unwrap();
    let exchange4 = recv(&mut ws).await;
    assert_eq!(exchange4["code"], 200);
    assert_eq!(exchange4["_temp"]["entityCountMap"]["61001"], 3);
    ws.send(Message::Binary(
        request(192, "logic.playerHandler.exchange4Buy", json!({"id":44001})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(193, "logic.playerHandler.exchangeBuy", json!({"id":45001})).into(),
    ))
    .await
    .unwrap();
    let exchange = recv(&mut ws).await;
    assert_eq!(exchange["code"], 200);
    assert_eq!(exchange["_temp"]["entityCountMap"]["61002"], 3);
    ws.send(Message::Binary(
        request(194, "logic.playerHandler.exchangeBuy", json!({"id":45001})).into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            195,
            "logic.playerHandler.exchange",
            json!({"exchangeId":2,"id":44010}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let ruins = recv(&mut ws).await;
    assert_eq!(ruins["code"], 200);
    assert_eq!(ruins["_temp"]["entityCountMap"]["61003"], 3);
    ws.send(Message::Binary(
        request(
            196,
            "logic.playerHandler.exchange",
            json!({"exchangeId":2,"id":44010}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            197,
            "logic.playerHandler.exchange",
            json!({"exchangeId":2,"id":5601}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let title = recv(&mut ws).await;
    assert_eq!(title["code"], 200);
    assert_eq!(title["_temp"]["entityCountMap"]["601"], 1);
    ws.send(Message::Binary(
        request(
            198,
            "logic.playerHandler.exchange",
            json!({"exchangeId":2,"id":5601}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        saved["privateActivities"]["spCampaigns"]["test-sp"]["times"],
        6
    );
    assert_eq!(saved["rankScores"]["sp_wish_times"], 6);
    ws.send(Message::Binary(
        request(
            184,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"spEvent_test-sp_pass"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    assert_eq!(
        saved["activity"]["map"]["spEvent_test-sp_login"]["rewards"][0]["status"],
        2
    );
    assert_eq!(
        saved["activity"]["map"]["spEvent_test-sp_loginAdvanced"]["rewards"][0]["status"],
        1
    );
    ws.send(Message::Binary(
        request(
            179,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["spEvent_test-sp_loginAdvanced"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    let offer_id = db2_protocol::sp_offers::base_id("test-sp");
    assert_eq!(
        saved["extra"]["goodsList"][offer_id.to_string()]["needPoint"],
        10
    );
    ws.send(Message::Binary(
        request(
            174,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":offer_id}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let bought = recv(&mut ws).await;
    assert_eq!(bought["code"], 200);
    assert_eq!(bought["_temp"]["entityCountMap"]["11"], 1);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        saved["privateActivities"]["spCampaigns"]["test-sp"]["credit"],
        10
    );
    assert_eq!(
        saved["extra"]["goodsList"][offer_id.to_string()]["privateUsed"],
        1
    );
    ws.send(Message::Binary(
        request(
            175,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":offer_id}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            176,
            "logic.playerHandler.buyGemGoods",
            json!({"id":offer_id+2,"costGem":5}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            177,
            "logic.playerHandler.buyGemGoods",
            json!({"id":offer_id+1,"costGem":5}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    ws.send(Message::Binary(
        request(
            178,
            "logic.playerHandler.costTopUpPoint",
            json!({"goodsId":offer_id+2}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 200);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let unlocked: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        unlocked["privateActivities"]["spCampaigns"]["test-sp"]["loginUnlocked"],
        true
    );
    assert_eq!(
        unlocked["privateActivities"]["spCampaigns"]["test-sp"]["passUnlocked"],
        true
    );
    assert_eq!(
        unlocked["privateActivities"]["spCampaigns"]["test-sp"]["credit"],
        15
    );
    let before_gem = unlocked["gem"].as_i64().unwrap();
    ws.send(Message::Binary(
        request(
            185,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"spEvent_test-sp_pass"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let fill = recv(&mut ws).await;
    assert_eq!(fill["code"], 200);
    assert_eq!(fill["gem"], before_gem - 20);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let filled: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        filled["privateActivities"]["spCampaigns"]["test-sp"]["passFilled"],
        10
    );
    ws.send(Message::Binary(
        request(
            186,
            "logic.playerHandler.fillTaskActive",
            json!({"activityName":"spEvent_test-sp_pass"}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let repeated = recv(&mut ws).await;
    assert_eq!(repeated["code"], 200);
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    let after_fill: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(after_fill["gem"], before_gem - 20);
    assert_eq!(
        unlocked["activity"]["map"]["spEvent_test-sp_loginAdvanced"]["rewards"][0]["status"],
        2
    );
    assert_eq!(
        unlocked["activity"]["map"]["spEvent_test-sp_topup"]["rewards"][0]["status"],
        2
    );
    assert_eq!(
        unlocked["activity"]["map"]["spEvent_test-sp_heroReward"]["rewards"][0]["status"],
        2
    );
    ws.send(Message::Binary(
        request(
            180,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["spEvent_test-sp_login","unknown"],"rewardIdxs":[0,0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(request(181,"logic.playerHandler.receiveActivityAward",json!({"activityNames":["spEvent_test-sp_login","spEvent_test-sp_pass","spEvent_test-sp_topup","spEvent_test-sp_loginAdvanced"],"rewardIdxs":[0,0,0,0]})).into())).await.unwrap();
    let claimed = recv(&mut ws).await;
    assert_eq!(claimed["code"], 200);
    assert_eq!(claimed["_temp"]["entityCountMap"]["11"], 5);
    assert_eq!(claimed["_temp"]["entityCountMap"]["61002"], 4);
    assert_eq!(claimed["_temp"]["entityCountMap"]["61001"], 3);
    ws.send(Message::Binary(
        request(
            182,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["spEvent_test-sp_login"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.send(Message::Binary(
        request(
            183,
            "logic.playerHandler.receiveActivityAward",
            json!({"activityNames":["spEvent_test-sp_heroReward"],"rewardIdxs":[0]}),
        )
        .into(),
    ))
    .await
    .unwrap();
    let hero_reward = recv(&mut ws).await;
    assert_eq!(hero_reward["code"], 200);
    assert_eq!(hero_reward["_temp"]["entityCountMap"]["601"], 1);
    db.execute("UPDATE ops_records SET data=?1 WHERE key='sp-banners'",[json!({"banners":[{"id":"test-sp","enabled":true,"start":now_ms/1000-1000,"end":now_ms/1000-10}]}).to_string()]).unwrap();
    ws.send(Message::Binary(
        request(
            173,
            "logic.playerHandler.spWish",
            json!({"activityName":"privateSpWish","times":1}),
        )
        .into(),
    ))
    .await
    .unwrap();
    assert_eq!(recv(&mut ws).await["code"], 500);
    ws.close(None).await.unwrap();
    task.abort();
}
