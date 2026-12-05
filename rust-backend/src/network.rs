//! Isolated migration harness, deliberately missing game and admin routes.
//! Never bind this experimental server to a public address.
use crate::{
    artifact_upgrade,
    auth::{AccountStore, AuthError},
    awakening::Awakening,
    boxes::{self, Choice},
    capsule,
    combat_input::CombatInputs,
    crafting::Crafting,
    drops::DropTables,
    endless,
    friendship::Friendships,
    gear::Gear,
    item_use,
    map_actions::MapActions,
    package, packages,
    player_ops::PlayerOps,
    request, response,
    rewards::Rewards,
    role_evolution::Evolution,
    role_star::RoleStar,
    sell,
    ship_upgrade::ShipProgress,
    soul::SoulProgress,
    star_sign, state,
    storage::{ProfileReader, ProfileStore, WriteError},
    task_claim::Claims,
    tasks::Tasks,
    team_equipment::TeamEquipment,
    training::Training,
};
use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    response::IntoResponse,
    routing::{get, post},
    Extension, Form, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct AppState {
    pub database: PathBuf,
    pub host: String,
    pub port: u16,
    /// Only populated for local migration tests. Not a production game service.
    pub rewards: Option<Arc<Rewards>>,
    pub tasks: Option<Arc<Tasks>>,
    pub claims: Option<Arc<Claims>>,
    pub drops: Option<Arc<DropTables>>,
    pub crafting: Option<Arc<Crafting>>,
    pub ships: Option<Arc<ShipProgress>>,
    pub souls: Option<Arc<SoulProgress>>,
    pub awakening: Option<Arc<Awakening>>,
    pub training: Option<Arc<Training>>,
    pub stars: Option<Arc<RoleStar>>,
    pub team_equipment: Option<Arc<TeamEquipment>>,
    pub evolution: Option<Arc<Evolution>>,
    pub gear: Option<Arc<Gear>>,
    pub player_ops: Option<Arc<PlayerOps>>,
    pub combat_inputs: Option<Arc<CombatInputs>>,
    pub endless_sweep: Option<Arc<endless::EndlessSweep>>,
    pub map_actions: Option<Arc<MapActions>>,
    pub friendships: Option<Arc<Friendships>>,
}
#[derive(Deserialize)]
struct Credentials {
    name: String,
    password: String,
}

#[derive(Clone, Debug)]
struct MailNotice {
    account: i64,
    event: String,
    body: Value,
}

async fn mail_notification_pump(path: PathBuf, notices: broadcast::Sender<MailNotice>) {
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let db = path.clone();
        let batch = tokio::task::spawn_blocking(move || -> rusqlite::Result<Vec<(i64, i64, String, Value)>> {
            let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let mut stmt = conn.prepare("SELECT id,account,event,data FROM notifications WHERE event IN ('onNewMail','onChat') ORDER BY id LIMIT 100")?;
            let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)))?;
            let mut out = Vec::new();
            for row in rows {
                let (id, account, event, raw) = row?;
                if let Ok(body) = serde_json::from_str(&raw) { out.push((id, account, event, body)); }
            }
            Ok(out)
        }).await;
        let Ok(Ok(batch)) = batch else { continue };
        if batch.is_empty() {
            continue;
        }
        for (_, account, event, body) in &batch {
            let _ = notices.send(MailNotice {
                account: *account,
                event: event.clone(),
                body: body.clone(),
            });
        }
        let ids: Vec<i64> = batch.iter().map(|row| row.0).collect();
        let db = path.clone();
        let _ = tokio::task::spawn_blocking(move || -> rusqlite::Result<()> {
            let mut conn = rusqlite::Connection::open_with_flags(
                db,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
            )?;
            conn.busy_timeout(std::time::Duration::from_secs(5))?;
            let tx = conn.transaction()?;
            for id in ids {
                tx.execute(
                    "DELETE FROM notifications WHERE id=?1 AND event IN ('onNewMail','onChat')",
                    [id],
                )?;
            }
            tx.commit()
        })
        .await;
    }
}

pub fn router(state: AppState) -> Router {
    let (notices, _) = broadcast::channel::<MailNotice>(1024);
    tokio::spawn(mail_notification_pump(
        state.database.clone(),
        notices.clone(),
    ));
    Router::new()
        .route("/", get(upgrade))
        .route("/health", get(health))
        .route("/user/register", post(register))
        .route("/user/login", post(login))
        .route("/user/serverInfo", get(servers).post(servers))
        .layer(Extension(notices))
        .with_state(state)
}
async fn health() -> Json<Value> {
    Json(json!({"status":"incomplete","production_ready":false}))
}
async fn servers() -> Json<Value> {
    Json(json!({"code":200,"serverList":[{"serverId":1,"oldServerId":1,"name":"Server 1"}]}))
}
async fn register(State(s): State<AppState>, Form(c): Form<Credentials>) -> Json<Value> {
    let result = tokio::task::spawn_blocking(move || {
        AccountStore::open(&s.database)?.register(&c.name, &c.password)
    })
    .await;
    Json(match result {
        Ok(Ok(())) => json!({"code":200}),
        Ok(Err(AuthError::InvalidCredentials)) => {
            json!({"code":500,"msg":"Tên 3–40 ký tự, mật khẩu 6–256 ký tự"})
        }
        Ok(Err(AuthError::DuplicateName)) => json!({"code":500,"msg":"Tên tài khoản đã tồn tại"}),
        _ => json!({"code":500,"msg":"Không thể đăng ký"}),
    })
}
async fn login(State(s): State<AppState>, Form(c): Form<Credentials>) -> Json<Value> {
    let result = tokio::task::spawn_blocking(move || {
        AccountStore::open(&s.database)?.login(&c.name, &c.password)
    })
    .await;
    Json(match result {
        Ok(Ok(Some((uid, token)))) => {
            json!({"code":200,"uid":uid.to_string(),"token":token,"age":18})
        }
        Ok(Ok(None)) => json!({"code":500,"msg":"Sai tài khoản hoặc mật khẩu"}),
        _ => json!({"code":500,"msg":"Không thể đăng nhập"}),
    })
}
async fn upgrade(
    State(s): State<AppState>,
    Extension(notices): Extension<broadcast::Sender<MailNotice>>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.max_message_size(256 * 1024)
        .on_upgrade(move |socket| connection(socket, s, notices.subscribe()))
}
async fn connection(
    mut socket: WebSocket,
    state: AppState,
    mut notices: broadcast::Receiver<MailNotice>,
) {
    let mut handshake = false;
    let mut acked = false;
    let mut uid = None;
    let mut selected = None;
    let mut recent: HashMap<u64, (Vec<u8>, Vec<u8>)> = HashMap::new();
    let mut mail_seen = HashSet::new();
    loop {
        let message = tokio::select! {
            incoming = socket.recv() => match incoming { Some(Ok(message)) => message, _ => break },
            notification = notices.recv() => {
                if let Ok(notice) = notification {
                    if selected.is_some() && uid == Some(notice.account) {
                        if notice.event == "onChat" {
                            if let Ok(frame) = crate::push("onChat", &notice.body) {
                                if socket.send(Message::Binary(frame.into())).await.is_err() { break; }
                            }
                        } else if let Some(id) = notice.body["mail"]["_id"].as_str() {
                            if mail_seen.insert(id.to_owned()) {
                                if let Ok(frame) = crate::push("onNewMail", &notice.body) {
                                    if socket.send(Message::Binary(frame.into())).await.is_err() { break; }
                                }
                            }
                        }
                    }
                }
                continue;
            }
        };
        let Message::Binary(bytes) = message else {
            continue;
        };
        let Ok(packets) = packages(&bytes) else { break };
        for (kind, body) in packets {
            let frame = match kind {
                1 => {
                    if serde_json::from_slice::<Value>(body).is_err() {
                        return;
                    }
                    handshake = true;
                    package(1,&serde_json::to_vec(&json!({"code":200,"sys":{"heartbeat":30,"dict":{},"protos":{"version":1,"server":{},"client":{}}}})).unwrap()).unwrap()
                }
                2 if handshake => {
                    acked = true;
                    package(3, b"").unwrap()
                }
                3 if acked => package(3, b"").unwrap(),
                4 if acked => {
                    let Ok(req) = request(body) else { return };
                    if let Some((original, encoded)) = recent.get(&req.id) {
                        if original != body {
                            return;
                        }
                        if socket
                            .send(Message::Binary(encoded.clone().into()))
                            .await
                            .is_err()
                        {
                            return;
                        }
                        continue;
                    }
                    let result = match req.route.as_str() {
                        "gate.gateHandler.queryEntry" => {
                            json!({"code":200,"host":state.host,"port":state.port})
                        }
                        "connector.entryHandler.entry" => {
                            selected = None;
                            mail_seen.clear();
                            let token = req.body.get("token").and_then(Value::as_str).unwrap_or("");
                            uid = if req.body.get("serverId").and_then(Value::as_i64) == Some(1) {
                                AccountStore::open(&state.database)
                                    .ok()
                                    .and_then(|db| db.account(token).ok().flatten())
                            } else {
                                None
                            };
                            if uid.is_some() {
                                json!({"code":200,"msg":""})
                            } else {
                                json!({"code":500,"msg":"Phiên đăng nhập không hợp lệ"})
                            }
                        }
                        "connector.playerHandler.getPlayers" if uid.is_some() => {
                            match ProfileReader::open(&state.database)
                                .and_then(|db| db.player(uid.unwrap()))
                            {
                                Ok(Some(p)) => {
                                    json!({"code":200,"players":[{"id":p.get("id"),"oldServerId":1,"name":p.get("name")}]})
                                }
                                Ok(None) => json!({"code":200,"players":[]}),
                                Err(_) => json!({"code":500,"msg":"Không thể đọc nhân vật"}),
                            }
                        }
                        "connector.playerHandler.entry" if uid.is_some() => {
                            let db = state.database.clone();
                            let account = uid.unwrap();
                            let expected = req.body.get("playerId").and_then(Value::as_i64);
                            let task_engine = state.tasks.clone();
                            let reward_catalog = state.rewards.clone();
                            let result = tokio::task::spawn_blocking(move || {
                                experimental_player_entry(
                                    &db,
                                    account,
                                    expected,
                                    task_engine.as_deref(),
                                    reward_catalog.as_deref(),
                                )
                            })
                            .await;
                            match result {
                                Ok(Ok((id, packed, known_mails))) => {
                                    selected = Some(id);
                                    mail_seen = known_mails;
                                    json!({"code":200,"player":packed})
                                }
                                _ => json!({"code":500,"msg":"Không tìm thấy nhân vật"}),
                            }
                        }
                        "logic.playerHandler.sendChat" | "chat.chatHandler.getGuildLast"
                            if uid.is_some() && selected.is_some() =>
                        {
                            let db = state.database.clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_chat_rpc(&db, account, player_id, &route, &args)
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý chat"}))
                        }
                        "logic.rankHandler.top50" | "logic.rankHandler.arenaTop50"
                            if uid.is_some() && selected.is_some() =>
                        {
                            let db = state.database.clone();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                crate::rank::query(&db, player_id, &route, &args).unwrap_or_else(
                                    |_| json!({"code":500,"msg":"Không thể tải xếp hạng"}),
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể tải xếp hạng"}))
                        }
                        "logic.shopHandler.buy" | "logic.shopHandler.refresh"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                if route.ends_with(".buy") {
                                    experimental_shop_buy_rpc(
                                        &db, &rewards, &tasks, account, player_id, &route, &args,
                                    )
                                } else {
                                    experimental_shop_refresh_rpc(
                                        &db, &rewards, &tasks, account, player_id, &route, &args,
                                    )
                                }
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể mua vật phẩm"}))
                        }
                        "logic.playerHandler.useItem"
                        | "logic.playerHandler.selectBoxReward"
                        | "logic.playerHandler.selectBoxReward2"
                            if uid.is_some() && selected.is_some() && state.rewards.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            let task_engine = state.tasks.clone();
                            let drop_tables = state.drops.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_box_rpc(
                                    &db,
                                    &rewards,
                                    account,
                                    player_id,
                                    &route,
                                    &args,
                                    task_engine.as_deref(),
                                    drop_tables.as_deref(),
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        route
                            if ["Stone", "Artifact", "Capsule", "StarSign"]
                                .iter()
                                .any(|t| {
                                    ["equip", "equipAll", "unEquip", "unEquipAll"]
                                        .iter()
                                        .any(|p| route == format!("logic.teamHandler.{p}{t}"))
                                })
                                && uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.gear.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let gear = state.gear.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_gear_rpc(
                                    &db, &rewards, &tasks, &gear, account, player_id, &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.playerHandler.setPhotoImg"
                        | "logic.playerHandler.setShipImg"
                        | "logic.playerHandler.setTitleImg"
                        | "logic.playerHandler.setChatSkin"
                        | "logic.playerHandler.setHideEqpt"
                        | "logic.playerHandler.buyActionPoint"
                        | "logic.playerHandler.buySkillPoint"
                        | "logic.playerHandler.buyCoin"
                        | "logic.playerHandler.signIn"
                        | "logic.playerHandler.viewAd"
                        | "logic.playerHandler.useGiftCode"
                        | "logic.playerHandler.rename"
                        | "logic.playerHandler.receiveActivityAward"
                        | "logic.playerHandler.updateRepeatReceiveActivityTime"
                        | "logic.playerHandler.activitySaveGem"
                        | "logic.playerHandler.activitySelectDropList"
                        | "logic.playerHandler.updateFreeActivity"
                        | "logic.playerHandler.fillTaskActive"
                        | "logic.playerHandler.fillLoginTopUp"
                        | "logic.playerHandler.spWish"
                        | "logic.playerHandler.rollDial"
                        | "logic.playerHandler.dreamRoll"
                        | "logic.playerHandler.scorePoint"
                        | "logic.playerHandler.receiveScorePointBoxReward"
                        | "logic.playerHandler.exchange2Buy"
                        | "logic.playerHandler.exchange4Buy"
                        | "logic.playerHandler.exchangeBuy"
                        | "logic.playerHandler.exchange"
                        | "logic.playerHandler.spWishExchangeBuy"
                        | "logic.playerHandler.buyGemGoods"
                        | "logic.playerHandler.topUpGoodsList"
                        | "logic.playerHandler.costTopUpPoint"
                        | "logic.playerHandler.costTopUpPoint2"
                        | "logic.playerHandler.incOnlineTime"
                        | "logic.pointHandler.adReward"
                        | "logic.mailHandler.send"
                        | "logic.mailHandler.read"
                        | "logic.mailHandler.receive"
                        | "logic.mailHandler.receiveAll"
                        | "logic.mailHandler.removeAllRead"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.player_ops.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let ops = state.player_ops.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_player_ops_rpc(
                                    &db, &rewards, &tasks, &ops, account, player_id, &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.smapHandler.endSmap"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.map_actions.is_some()
                                && state.combat_inputs.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let actions = state.map_actions.as_ref().unwrap().clone();
                            let combat = state.combat_inputs.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_end_smap_loss_rpc(
                                    &db, &rewards, &tasks, &actions, &combat, account, player_id,
                                    &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.smapHandler.beginSmap"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.map_actions.is_some()
                                && state.combat_inputs.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let actions = state.map_actions.as_ref().unwrap().clone();
                            let combat = state.combat_inputs.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_begin_smap_rpc(
                                    &db, &rewards, &tasks, &actions, &combat, account, player_id,
                                    &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.smapHandler.receiveBmapAward"
                        | "logic.smapHandler.buyMapType5Times"
                        | "logic.smapHandler.resetSmapTimes"
                        | "logic.smapHandler.skip"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.map_actions.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let actions = state.map_actions.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_map_actions_rpc(
                                    &db, &rewards, &tasks, &actions, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.endlessHandler.buyFruitMapTimes"
                        | "logic.endlessHandler.resetSetPursuitTeamTimes"
                        | "logic.endlessHandler.setPursuitTeamIndexs"
                        | "logic.endlessHandler.skip"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.combat_inputs.is_some()
                                && state.endless_sweep.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let combat = state.combat_inputs.as_ref().unwrap().clone();
                            let sweep = state.endless_sweep.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_endless_ops_rpc(
                                    &db, &rewards, &tasks, &combat, &sweep, account, player_id,
                                    &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.unlockFriendship"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.friendships.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let friendships = state.friendships.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_friendship_rpc(
                                    &db,
                                    &rewards,
                                    &tasks,
                                    &friendships,
                                    account,
                                    player_id,
                                    &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.resetRole"
                        | "logic.teamHandler.evolveRole"
                        | "logic.teamHandler.increaseEvolveSkillSuccessRate"
                        | "logic.teamHandler.evolveRoleSkill"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.evolution.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let evolution = state.evolution.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_evolution_rpc(
                                    &db, &rewards, &tasks, &evolution, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.useExpItem"
                        | "logic.teamHandler.useExpItemMax"
                        | "logic.teamHandler.upgradeEquipment"
                        | "logic.teamHandler.upgradeEquipmentMax"
                        | "logic.teamHandler.upgradeAllEquipmentMax"
                        | "logic.teamHandler.evolveEquipment"
                        | "logic.teamHandler.evolveAllEquipment"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.team_equipment.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let equipment = state.team_equipment.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_equipment_rpc(
                                    &db, &rewards, &tasks, &equipment, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.privateUpgradeAllToFive"
                        | "logic.teamHandler.upgradeRoleStar"
                        | "logic.teamHandler.roleBreak"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.stars.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let stars = state.stars.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_star_rpc(
                                    &db, &rewards, &tasks, &stars, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.upgradeRoleSkill"
                        | "logic.teamHandler.upgradeRoleAwakeSkill"
                        | "logic.teamHandler.unlockRoleTrain"
                        | "logic.teamHandler.trainRole"
                        | "logic.teamHandler.resetRoleTrain"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.training.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let training = state.training.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_training_rpc(
                                    &db, &rewards, &tasks, &training, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.upgradeRoleAwakeLevel"
                        | "logic.teamHandler.increaseAwakeLevelUpgradeSuccessRate"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.awakening.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let awakening = state.awakening.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_awake_rpc(
                                    &db, &rewards, &tasks, &awakening, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.teamHandler.soulRole"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.souls.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let souls = state.souls.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_soul_rpc(
                                    &db, &rewards, &tasks, &souls, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.bagHandler.sell"
                        | "logic.bagHandler.upgradeStarSign"
                        | "logic.bagHandler.decomposeStarSign"
                        | "logic.bagHandler.resetCapsule"
                        | "logic.bagHandler.saveResetCapsule"
                        | "logic.bagHandler.composeCapsule"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_capsule_rpc(
                                    &db, &rewards, &tasks, account, player_id, &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.bagHandler.upgradeShipStar"
                        | "logic.bagHandler.upgradeShipSkill"
                        | "logic.bagHandler.upgradeShip"
                        | "logic.bagHandler.addShipExperience"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.ships.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let ships = state.ships.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_ship_rpc(
                                    &db, &rewards, &tasks, &ships, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.bagHandler.composeRole"
                        | "logic.bagHandler.composeItem"
                        | "logic.bagHandler.composeArtifact"
                        | "logic.bagHandler.composeFruit"
                        | "logic.bagHandler.composeShip"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.crafting.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let crafting = state.crafting.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_crafting_rpc(
                                    &db, &rewards, &tasks, &crafting, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.bagHandler.increaseArtifactUpgradeStarSuccessRate"
                        | "logic.bagHandler.upgradeStarArtifact"
                        | "logic.bagHandler.increaseFruitUpgradeStarSuccessRate"
                        | "logic.bagHandler.upgradeStarFruit"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_artifact_rpc(
                                    &db, &rewards, &tasks, account, player_id, &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.playerHandler.useAllBox"
                        | "logic.playerHandler.receiveHonourReward"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_bulk_rpc(
                                    &db, &rewards, &tasks, account, player_id, &route, &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        "logic.playerHandler.receiveTaskAward"
                        | "logic.playerHandler.receiveTaskActiveAward"
                            if uid.is_some()
                                && selected.is_some()
                                && state.rewards.is_some()
                                && state.tasks.is_some()
                                && state.claims.is_some() =>
                        {
                            let db = state.database.clone();
                            let rewards = state.rewards.as_ref().unwrap().clone();
                            let tasks = state.tasks.as_ref().unwrap().clone();
                            let claims = state.claims.as_ref().unwrap().clone();
                            let account = uid.unwrap();
                            let player_id = selected.unwrap();
                            let route = req.route.clone();
                            let args = req.body.clone();
                            tokio::task::spawn_blocking(move || {
                                experimental_task_rpc(
                                    &db, &rewards, &tasks, &claims, account, player_id, &route,
                                    &args,
                                )
                            })
                            .await
                            .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý"}))
                        }
                        _ if uid.is_none() => json!({"code":500,"msg":"Chưa đăng nhập"}),
                        _ if req.route.starts_with("logic.") && selected.is_none() => {
                            json!({"code":500,"msg":"Chưa chọn nhân vật"})
                        }
                        _ => json!({"code":500,"msg":"Chức năng chưa chuyển sang Rust"}),
                    };
                    if req.id == 0 {
                        continue;
                    }
                    let encoded = response(req.id, &result).unwrap();
                    if recent.len() >= 256 {
                        recent.clear();
                    }
                    recent.insert(req.id, (body.to_vec(), encoded.clone()));
                    encoded
                }
                _ => return,
            };
            if socket.send(Message::Binary(frame.into())).await.is_err() {
                return;
            }
        }
    }
}

fn experimental_shop_buy_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    db.mutate(account, now / 1000, |tx, player| {
        if player["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(player, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = player.clone();
        let entity_count_map = crate::shop_buy::buy(tx, rewards, player, args, now)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(
            &before,
            player,
            route,
            serde_json::Map::from_iter([("entityCountMap".into(), entity_count_map)]),
        )
        .map_err(|_| WriteError::Rejected)
    })
    .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể mua vật phẩm"}))
}

fn experimental_shop_refresh_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    db.mutate(account, now / 1000, |tx, player| {
        if player["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(player, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = player.clone();
        crate::shop_refresh::refresh(tx, rewards, player, args, now)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, player, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, player, route, serde_json::Map::new())
            .map_err(|_| WriteError::Rejected)
    })
    .unwrap_or_else(|_| json!({"code":500,"msg":"Không thể làm mới cửa hàng"}))
}

fn experimental_chat_rpc(
    path: &std::path::Path,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    db.mutate(account, now / 1000, |tx, player| {
        if player["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        crate::chat::execute(tx, player, route, args, now)
    })
    .unwrap_or_else(|_| json!({"code":500,"msg":"Chat không hợp lệ hoặc gửi quá nhanh"}))
}

/// Test-only bridge. Full login, profile refresh, task refresh and other routes are not yet ported.
fn experimental_box_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
    tasks: Option<&Tasks>,
    drops: Option<&DropTables>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let index = match args.get("bagIndex") {
        Some(Value::String(v)) if !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()) => {
            v.parse::<i64>().ok()
        }
        Some(Value::Number(n)) => n.as_i64().filter(|v| *v >= 0),
        _ => None,
    };
    let count = args.get("itemCount").and_then(Value::as_i64);
    let (Some(index), Some(count)) = (index, count) else {
        return json!({"code":500,"msg":"Thông số không hợp lệ"});
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,player|{
        if player["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}
        if let Some(t)=tasks {state::refresh_time(player,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,player,now).map_err(|_|WriteError::Rejected)?;t.refresh_from_db(tx,&rewards.entities,player,now).map_err(|_|WriteError::Rejected)?;}
        let before=player.clone();let item_id=before.pointer("/bag/items").and_then(|v|v.get(index.to_string())).and_then(|v|v["kindId"].as_i64()).ok_or(WriteError::Rejected)?;
        let temp=if route.ends_with("useItem"){
            let received=if let Some(drops)=drops {item_use::use_item(rewards,drops,player,index,count,now).map_err(|_|WriteError::Rejected)?}else{boxes::open(rewards,player,index,count,now).map_err(|_|WriteError::Rejected)?};
            let mut t=serde_json::Map::new();if received.as_object().is_some_and(|v|!v.is_empty()){t.insert("entityCountMap".into(),received);}t
        }else{
            let choice=if route.ends_with("selectBoxReward"){
                let indices=args.get("rewardIdxs").and_then(Value::as_array).ok_or(WriteError::Rejected)?.iter().map(|v|v.as_u64().and_then(|n|usize::try_from(n).ok()).ok_or(WriteError::Rejected)).collect::<Result<Vec<_>,_>>()?;Choice::Indices(indices)
            }else{
                let raw=args.get("rewardIdxCountMap").and_then(Value::as_object).ok_or(WriteError::Rejected)?;let mut counts=Vec::new();
                for(k,v)in raw{let i=k.parse::<usize>().map_err(|_|WriteError::Rejected)?;if i.to_string()!=*k{return Err(WriteError::Rejected)}counts.push((i,v.as_i64().ok_or(WriteError::Rejected)?));}Choice::Counts(counts)
            };
            boxes::select(rewards,player,index,count,choice,args.get("clientContentRevision").and_then(Value::as_i64),now).map_err(|_|WriteError::Rejected)?.as_object().cloned().ok_or(WriteError::Rejected)?
        };
        let detail=json!({"player":player_id,"item":item_id,"count":count});
        let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;
        if action=="useItem" {let key=format!("useItem{item_id}Count");tx.execute("INSERT INTO task_counters VALUES(?1,?2,'*',?3) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,key,count])?;}
        if let Some(t)=tasks {t.refresh_from_db(tx,&rewards.entities,player,now).map_err(|_|WriteError::Rejected)?;}
        state::delta(&before,player,route,temp).map_err(|_|WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể mở rương"}))
}

/// Partial player entry for the loopback harness; pending all profile refreshes and offline automation.
fn experimental_player_entry(
    path: &std::path::Path,
    account: i64,
    expected: Option<i64>,
    tasks: Option<&Tasks>,
    rewards: Option<&Rewards>,
) -> Result<(i64, String, HashSet<String>), WriteError> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use chrono::{TimeZone, Utc};
    use flate2::{write::GzEncoder, Compression};
    use std::{
        io::Write,
        time::{SystemTime, UNIX_EPOCH},
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| WriteError::Rejected)?
        .as_millis() as i64;
    let formatted = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(chrono::Duration::hours(7))
        .ok_or(WriteError::Rejected)?
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let mut store = ProfileStore::open(path)?;
    let (id,data,known_mails)=store.mutate(account,now/1000,|tx,p|{
        let id=p["id"].as_i64().ok_or(WriteError::Rejected)?;if Some(id)!=expected{return Err(WriteError::Rejected)}
        if let (Some(t),Some(r))=(tasks,rewards){state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&r.entities,p,now).map_err(|_|WriteError::Rejected)?;t.refresh_from_db(tx,&r.entities,p,now).map_err(|_|WriteError::Rejected)?;}
        if p["activity"]["map"].is_object() {let offers=crate::goods_catalog::load(tx,now).map_err(|_|WriteError::Rejected)?;crate::goods_catalog::refresh(p,&offers,now).map_err(|_|WriteError::Rejected)?;}
        if p["activity"]["map"].is_object() && p["task"]["dailyActivePoint"].is_i64() {if let Some(rewards)=rewards {crate::offer_catalog::refresh_all(tx,p,rewards,now)?;}}
        if p["activity"].is_object() {let cfg=crate::exchange_catalog::load(tx).map_err(|_|WriteError::Rejected)?;crate::exchange_catalog::refresh(p,&cfg,now).map_err(|_|WriteError::Rejected)?;}
        if let Some(rewards) = rewards {crate::shop_refresh::refresh_due(tx,rewards,p,now)?;}
        p["atime"]=json!(now);p["privateOnlineClock"]=json!(now);
        let extra=p.get_mut("extra").and_then(Value::as_object_mut).ok_or(WriteError::InvalidProfile)?;extra.insert("serverTime".into(),json!(now));extra.insert("serverTimeStr".into(),json!(formatted));
        let mut view=p.clone();let server=p.get("serverId").and_then(Value::as_i64).ok_or(WriteError::InvalidProfile)?;let guild=p.get("guildId").and_then(Value::as_i64).ok_or(WriteError::InvalidProfile)?;
        let mut history=serde_json::Map::new();
        for (kind,name,scope) in [(1,"worldList",server),(2,"guildList",guild),(3,"allServerList",0)]{
            let mut messages=Vec::new();if kind!=2||scope!=0 {let mut stmt=tx.prepare("SELECT data FROM chat_messages WHERE kind=?1 AND scope=?2 ORDER BY id DESC LIMIT 100")?;let rows=stmt.query_map(rusqlite::params![kind,scope],|r|r.get::<_,String>(0))?;for raw in rows{messages.push(serde_json::from_str::<Value>(&raw?)?);}messages.reverse();}history.insert(name.into(),Value::Array(messages));
        }
        view["extra"]["chat"]=Value::Object(history);
        let bytes=serde_json::to_vec(&view)?;let mut zipped=GzEncoder::new(Vec::new(),Compression::default());zipped.write_all(&bytes).map_err(|_|WriteError::Rejected)?;let data=zipped.finish().map_err(|_|WriteError::Rejected)?;let known_mails=p["extra"]["mails"].as_array().map(|mails|mails.iter().filter_map(|m|m["_id"].as_str().map(str::to_owned)).collect()).unwrap_or_default();Ok((id,STANDARD.encode(data),known_mails))
    })?;
    Ok((id, data, known_mails))
}

fn experimental_task_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    claims: &Claims,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        claims
            .handle(tx, tasks, rewards, p, route, args, now)
            .map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nhận thưởng nhiệm vụ"}))
}

fn experimental_bulk_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let result=if route.ends_with("useAllBox"){boxes::open_all(rewards,p,now)}else{boxes::honour(rewards,p,args.get("level").and_then(Value::as_i64).ok_or(WriteError::Rejected)?,now)}.map_err(|_|WriteError::Rejected)?;
  let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;let detail=json!({"player":player_id,"item":null,"count":args.get("itemCount").cloned().unwrap_or(json!(0))});tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;let mut temp=serde_json::Map::new();if result.as_object().is_some_and(|o|!o.is_empty()){temp.insert("entityCountMap".into(),result);}state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nhận thưởng"}))
}

fn experimental_artifact_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let index = match args.get("bagIndex") {
        Some(Value::String(v)) if !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()) => {
            v.parse::<i64>().ok()
        }
        Some(Value::Number(n)) => n.as_i64().filter(|v| *v >= 0),
        _ => None,
    };
    let Some(index) = index else {
        return json!({"code":500,"msg":"Ô túi không hợp lệ"});
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let typ = if route.contains("Artifact") {
            "artifact"
        } else {
            "fruit"
        };
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let temp = artifact_upgrade::upgrade(
            &rewards.entities,
            p,
            index,
            typ,
            action.starts_with("increase"),
            now,
        )
        .map_err(|_| WriteError::Rejected)?
        .as_object()
        .cloned()
        .ok_or(WriteError::Rejected)?;
        let detail = json!({"player":player_id,"count":1});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![now / 1000, action, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng sao"}))
}

fn experimental_crafting_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    crafting: &Crafting,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;let granted=crafting.compose(rewards,p,action,args,now).map_err(|_|WriteError::Rejected)?;
  let count=if action=="composeItem"{granted.as_object().ok_or(WriteError::Rejected)?.values().try_fold(0i64,|sum,n|sum.checked_add(n.as_i64()?)).ok_or(WriteError::Rejected)?}else{1};
  let detail=json!({"player":player_id,"count":count});tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;
  if let Some(key)=match action{"composeRole"=>Some("composeRoleTimes"),"composeItem"=>Some("composeStoneCount"),_=>None}{tx.execute("INSERT INTO task_counters VALUES(?1,?2,'*',?3) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,key,count])?;}
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;let mut temp=serde_json::Map::new();if granted.as_object().is_some_and(|o|!o.is_empty()){temp.insert("entityCountMap".into(),granted);}state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể hợp thành"}))
}

fn experimental_ship_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    ships: &ShipProgress,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let index = match args.get("bagIndex") {
        Some(Value::String(v)) if !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()) => {
            v.parse::<i64>().ok()
        }
        Some(Value::Number(n)) => n.as_i64().filter(|v| *v >= 0),
        _ => None,
    };
    let Some(index) = index else {
        return json!({"code":500,"msg":"Ô túi không hợp lệ"});
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;ships.apply(&rewards.entities,p,index,action,args,now).map_err(|_|WriteError::Rejected)?;
  let detail=json!({"player":player_id,"count":1});tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;
  if action=="addShipExperience"{let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;for(key,scope) in [("addShipExpTimes","*"),("dailyAddShipExpTimes",day)]{tx.execute("INSERT INTO task_counters VALUES(?1,?2,?3,1) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,key,scope])?;}}
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;state::delta(&before,p,route,serde_json::Map::new()).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng đồng hành"}))
}

fn experimental_capsule_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let granted = if action == "sell" {
            sell::sell(&rewards.entities, p, args, now).map_err(|_| WriteError::Rejected)?
        } else if action.contains("StarSign") {
            star_sign::apply(rewards, p, action, args, now).map_err(|_| WriteError::Rejected)?
        } else {
            capsule::apply(&rewards.entities, p, action, args, now)
                .map_err(|_| WriteError::Rejected)?
        };
        let detail = json!({"player":player_id,"count":1});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![now / 1000, action, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let mut temp = serde_json::Map::new();
        if granted.as_object().is_some_and(|o| !o.is_empty()) {
            temp.insert("entityCountMap".into(), granted);
        }
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể xử lý capsule"}))
}

fn experimental_soul_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    souls: &SoulProgress,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        souls
            .apply(&rewards.entities, p, args, now)
            .map_err(|_| WriteError::Rejected)?;
        let detail = json!({"player":player_id,"team":args.get("teamIndex")});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,'soulRole',?2)",
            rusqlite::params![now / 1000, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, serde_json::Map::new()).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng Chiến Hồn"}))
}

fn experimental_awake_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    awakening: &Awakening,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let temp = awakening
            .apply(&rewards.entities, p, action, args, now)
            .map_err(|_| WriteError::Rejected)?
            .as_object()
            .cloned()
            .ok_or(WriteError::Rejected)?;
        let detail = json!({"player":player_id,"team":args.get("teamIndex")});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![now / 1000, action, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể thức tỉnh"}))
}

fn experimental_training_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    training: &Training,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;let temp=training.apply(rewards,p,action,args,now).map_err(|_|WriteError::Rejected)?.as_object().cloned().ok_or(WriteError::Rejected)?;
  let mut detail=json!({"player":player_id,"team":args.get("teamIndex")});if action=="upgradeRoleSkill"||action=="upgradeRoleAwakeSkill"{let count=before["skillPoint"].as_i64().ok_or(WriteError::Rejected)?-p["skillPoint"].as_i64().ok_or(WriteError::Rejected)?;detail["skillUpgrades"]=json!(count);let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;for(key,scope) in [("skillLevel","*"),("dailyUpgradeSkillTimes",day)]{tx.execute("INSERT INTO task_counters VALUES(?1,?2,?3,?4) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,key,scope,count])?;}}
  tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng kỹ năng hoặc tu luyện"}))
}

fn experimental_star_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    stars: &RoleStar,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let temp = if action == "privateUpgradeAllToFive" {
            let preview = match args.get("preview") {
                None => true,
                Some(Value::Bool(v)) => *v,
                _ => return Err(WriteError::Rejected),
            };
            let report = stars
                .bulk_five(&rewards.entities, p, preview, now)
                .map_err(|_| WriteError::Rejected)?;
            let mut temp = report.as_object().cloned().ok_or(WriteError::Rejected)?;
            temp.insert("preview".into(), json!(preview));
            if preview {
                temp.insert("route".into(), json!(route));
                return Ok(json!({"code":200,"_temp":temp}));
            }
            if report["roleCount"].as_u64().unwrap_or(0) > 0 {
                let mut detail = report.as_object().cloned().ok_or(WriteError::Rejected)?;
                detail.insert("player".into(), json!(player_id));
                tx.execute(
                    "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
                    rusqlite::params![now / 1000, action, Value::Object(detail).to_string()],
                )?;
            }
            temp
        } else {
            let temp = stars
                .apply(&rewards.entities, p, action, args, now)
                .map_err(|_| WriteError::Rejected)?
                .as_object()
                .cloned()
                .ok_or(WriteError::Rejected)?;
            let detail = json!({"player":player_id,"team":args.get("teamIndex")});
            tx.execute(
                "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
                rusqlite::params![now / 1000, action, detail.to_string()],
            )?;
            temp
        };
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng sao tướng"}))
}

fn experimental_equipment_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    equipment: &TeamEquipment,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;let temp=equipment.apply(&rewards.entities,p,action,args,now).map_err(|_|WriteError::Rejected)?.as_object().cloned().ok_or(WriteError::Rejected)?;let mut detail=json!({"player":player_id,"team":args.get("teamIndex")});let mut counter=None;
  if action.starts_with("upgrade")&&action.contains("Equipment") {let raw=args.get("teamIndex").ok_or(WriteError::Rejected)?;let idx=match raw{Value::Number(n)=>n.as_i64(),Value::String(s)=>s.parse::<i64>().ok(),_=>None}.ok_or(WriteError::Rejected)?.to_string();let new=&p["team"]["roles"][&idx]["equipments"];let old=&before["team"]["roles"][&idx]["equipments"];let mut amount=0;for(k,item)in new.as_object().ok_or(WriteError::Rejected)?{if k.starts_with("evlItem_"){amount+=item["level"].as_i64().ok_or(WriteError::Rejected)?-old[k]["level"].as_i64().ok_or(WriteError::Rejected)?;}}detail["equipmentUpgrades"]=json!(amount);counter=Some(("dailyUpgradeEquipmentTimes",amount));}
  else if action=="useExpItem"||action=="useExpItemMax"{counter=Some(("dailyUseExperienceItemTimes",1));}
  tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,detail.to_string()])?;
  if let Some((name,amount))=counter{if amount>0{let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;tx.execute("INSERT INTO task_counters VALUES(?1,?2,?3,?4) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,name,day,amount])?;}}
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nâng tướng hoặc trang bị"}))
}

fn experimental_evolution_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    evolution: &Evolution,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let temp = evolution
            .apply(rewards, p, action, args, now)
            .map_err(|_| WriteError::Rejected)?
            .as_object()
            .cloned()
            .ok_or(WriteError::Rejected)?;
        let detail = json!({"player":player_id,"team":args.get("teamIndex")});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![now / 1000, action, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể đặt lại hoặc tiến hóa"}))
}

fn experimental_gear_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    gear: &Gear,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        gear.apply(rewards, p, action, args, now)
            .map_err(|_| WriteError::Rejected)?;
        let detail = json!({"player":player_id,"team":args.get("teamIndex")});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![now / 1000, action, detail.to_string()],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, serde_json::Map::new()).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể thay trang bị"}))
}

fn experimental_player_ops_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    ops: &PlayerOps,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use rusqlite::OptionalExtension;
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}
  state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;
  crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let action=route.rsplit('.').next().ok_or(WriteError::Rejected)?;
  if matches!(action,"receiveActivityAward" | "updateRepeatReceiveActivityTime" | "activitySaveGem" | "activitySelectDropList" | "updateFreeActivity" | "fillTaskActive" | "fillLoginTopUp" | "scorePoint" | "receiveScorePointBoxReward" | "dreamRoll" | "rollDial" | "spWish") {crate::offer_catalog::refresh_all(tx,p,rewards,now)?;}
  if action=="exchange2Buy" {let cfg=crate::exchange_catalog::load(tx).map_err(|_|WriteError::Rejected)?;crate::exchange_catalog::refresh(p,&cfg,now).map_err(|_|WriteError::Rejected)?;}
  if action=="exchange4Buy" {let cfg=crate::exchange4::load(tx)?;crate::exchange4::refresh(p,&cfg,now)?;}
  if action=="exchangeBuy" {let cfg=crate::exchange4::load_named(tx,"exchange")?;crate::exchange4::refresh_named(p,&cfg,"exchange",now)?;}
  if action=="exchange" {for name in ["privateGuild","privateRuins"] {let cfg=if name=="privateRuins" {crate::exchange4::load_named_with_entities(tx,name,now,&rewards.entities)?} else {crate::exchange4::load_named_at(tx,name,now)?};crate::exchange4::refresh_named(p,&cfg,name,now)?;}}
  if action=="spWishExchangeBuy" {let cfg=crate::sp_exchange::load(tx,now)?;crate::sp_exchange::refresh(p,&cfg,now)?;}
  if matches!(action,"buyGemGoods" | "costTopUpPoint" | "costTopUpPoint2") {let offers=crate::goods_catalog::load(tx,now).map_err(|_|WriteError::Rejected)?;crate::goods_catalog::refresh(p,&offers,now).map_err(|_|WriteError::Rejected)?;crate::offer_catalog::refresh_all(tx,p,rewards,now)?;}
  let before=p.clone();
  let config=if action=="signIn" {let data:Option<String>=tx.query_row("SELECT data FROM ops_records WHERE key='activity:signIn'",[],|r|r.get(0)).optional()?;match data {Some(s)=>serde_json::from_str(&s).map_err(|_|WriteError::Rejected)?,None=>json!({})}}else{json!({})};
  let temp=if action=="spWish" {crate::sp_banner::wish(tx,p,rewards,args,now)?} else if action=="rollDial" {crate::activity_wheel::spin(tx,p,rewards,args,now)?} else if action=="dreamRoll" {crate::dream_board::roll(tx,p,rewards,args,now)?} else if matches!(action,"scorePoint" | "receiveScorePointBoxReward") {crate::star_score::act(tx,p,rewards,action,args,now)?} else if matches!(action,"buyGemGoods" | "costTopUpPoint" | "costTopUpPoint2") {let counts=crate::goods_catalog::buy(tx,rewards,p,action,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if action=="topUpGoodsList" {crate::offer_catalog::refresh_all(tx,p,rewards,now)?;serde_json::Map::from_iter([("privateLocalPurchase".into(),json!(true))])} else if action=="exchange2Buy" {let counts=crate::exchange_catalog::buy(tx,rewards,p,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if action=="exchange4Buy" {let counts=crate::exchange4::buy(tx,p,rewards,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if action=="exchangeBuy" {let counts=crate::exchange4::buy_named(tx,p,rewards,args,"exchange","logic.playerHandler.exchangeBuy",now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if action=="exchange" {let counts=crate::exchange4::buy_dream_or_guild(tx,p,rewards,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if action=="spWishExchangeBuy" {let counts=crate::sp_exchange::buy(tx,p,rewards,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts),("privateLocalPurchase".into(),json!(true))])} else if matches!(action,"activitySaveGem" | "activitySelectDropList" | "updateFreeActivity" | "fillTaskActive" | "fillLoginTopUp") {crate::activity_task_claim::control(tx,p,action,args,now)?;serde_json::Map::new()} else if action=="updateRepeatReceiveActivityTime" {tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",rusqlite::params![now/1000,json!({"player":player_id,"route":route,"args":args,"rewards":[]}).to_string()])?;serde_json::Map::new()} else if action=="send" {crate::mail_send::send(tx,p,args,now)?;serde_json::Map::new()} else if action=="rename" {crate::rename::rename(tx,p,args.get("name").unwrap_or(&Value::Null),now)?;serde_json::Map::new()} else if action=="useGiftCode" {let counts=crate::gift_code::redeem(tx,rewards,p,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts)])} else if action=="receiveActivityAward" {let counts=crate::activity_task_claim::claim(tx,rewards,p,args,now)?;serde_json::Map::from_iter([("entityCountMap".into(),counts)])} else {ops.apply(rewards,p,action,args,&config,now).map_err(|_|WriteError::Rejected)?.as_object().cloned().ok_or(WriteError::Rejected)?};
  if let Some(key)=match action {"buyCoin"=>Some("dailyBuyCoinTimes"),"buyActionPoint"=>Some("dailyBuyActionPointTimes"),_=>None}{let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;tx.execute("INSERT INTO task_counters VALUES(?1,?2,?3,1) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,key,day])?;}
  if !matches!(action,"buyGemGoods" | "costTopUpPoint" | "costTopUpPoint2" | "scorePoint" | "receiveScorePointBoxReward" | "dreamRoll" | "rollDial" | "spWish") && action!="topUpGoodsList" && action!="exchange" && action!="exchangeBuy" && action!="exchange2Buy" && action!="exchange4Buy" && action!="spWishExchangeBuy" && action!="send" && action!="useGiftCode" && action!="rename" && action!="receiveActivityAward" && action!="updateRepeatReceiveActivityTime" && !matches!(action,"activitySaveGem" | "activitySelectDropList" | "updateFreeActivity" | "fillTaskActive" | "fillLoginTopUp") {tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",rusqlite::params![now/1000,action,json!({"player":player_id}).to_string()])?;}
  tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  if matches!(action,"receiveActivityAward" | "activitySaveGem" | "activitySelectDropList" | "updateFreeActivity" | "fillTaskActive" | "fillLoginTopUp" | "dreamRoll" | "spWish") {crate::offer_catalog::refresh_all(tx,p,rewards,now)?;}
  let mut response=state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)?;
  if action=="useGiftCode" || action=="receiveActivityAward" {response["gem"]=p["gem"].clone();}
  if action=="rename" {for key in ["name","gem","costGem"] {response[key]=p[key].clone();}}
  if matches!(action,"exchange2Buy" | "spWishExchangeBuy" | "buyGemGoods" | "costTopUpPoint" | "costTopUpPoint2" | "topUpGoodsList") && p["extra"]["goodsList"].is_object() {response["extra"]["goodsList"]=p["extra"]["goodsList"].clone();}
  if action=="updateRepeatReceiveActivityTime" || action=="updateFreeActivity" {response["activity"]=json!({"map":p["activity"]["map"],"privateIcon":p["activity"]["privateIcon"],"privateIconOrder":p["activity"]["privateIconOrder"],"privateIconImage":p["activity"]["privateIconImage"],"privateLobbyEvents":p["activity"]["privateLobbyEvents"]});}
  Ok(response)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể thực hiện thao tác"}))
}

fn experimental_friendship_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    friendships: &Friendships,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        friendships
            .unlock(&rewards.entities, p, args)
            .map_err(|_| WriteError::Rejected)?;
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,?2,?3)",
            rusqlite::params![
                now / 1000,
                "unlockFriendship",
                json!({"player":player_id,"team":args.get("teamIndex")}).to_string()
            ],
        )?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, serde_json::Map::new()).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể mở duyên phận"}))
}

fn experimental_endless_ops_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    combat: &CombatInputs,
    sweep: &endless::EndlessSweep,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now).map_err(|_| WriteError::Rejected)?;
        endless::refresh(p).map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let mut temp=serde_json::Map::new();
        if action=="skip" {
            let result=sweep.skip(rewards,p,now).map_err(|_|WriteError::Rejected)?;
            temp.insert("entityCountMap".into(),result);
            tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'endless_skip',?2)",rusqlite::params![now/1000,json!({"player":player_id}).to_string()])?;
            let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;
            tx.execute("INSERT INTO task_counters VALUES(?1,'dailyEndlessSkipTimes',?2,1) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,day])?;
        } else { endless::apply(rewards, combat, p, action, args, now).map_err(|_| WriteError::Rejected)?; }
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể thực hiện thao tác Xà Đạo"}))
}

fn experimental_map_actions_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    actions: &MapActions,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use rusqlite::OptionalExtension;
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result = db.mutate(account, now / 1000, |tx, p| {
        if p["id"].as_i64() != Some(player_id) {
            return Err(WriteError::Rejected);
        }
        state::refresh_time(p, now).map_err(|_| WriteError::Rejected)?;
        crate::daily_vouchers::refresh(&rewards.entities, p, now).map_err(|_| WriteError::Rejected)?;
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        let before = p.clone();
        let action = route.rsplit('.').next().ok_or(WriteError::Rejected)?;
        let settings = if action == "receiveBmapAward" {
            let data: Option<String> = tx
                .query_row(
                    "SELECT data FROM ops_records WHERE key='economy:rewards'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            match data {
                Some(x) => serde_json::from_str(&x).map_err(|_| WriteError::Rejected)?,
                None => json!({}),
            }
        } else {
            json!({})
        };
        let response=if action=="skip" {actions.skip(rewards,p,args,now)}else{actions.apply(rewards,p,action,args,&settings,now)}.map_err(|_|WriteError::Rejected)?;
        let temp=response.as_object().cloned().ok_or(WriteError::Rejected)?;
        if action=="skip" {
            let sid=args.get("smapId").and_then(Value::as_i64).ok_or(WriteError::Rejected)?;
            let count=args.get("times").and_then(Value::as_i64).ok_or(WriteError::Rejected)?;
            let typ=actions.stage_type(sid).map_err(|_|WriteError::Rejected)?;
            tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'skip_smap',?2)",rusqlite::params![now/1000,json!({"player":player_id,"smap":sid,"count":count}).to_string()])?;
            tx.execute("INSERT INTO event_metrics(player,metric,amount,created) VALUES(?1,'adventure_wins',?2,?3)",rusqlite::params![player_id,count,now/1000])?;
            let day=p["privateDay"].as_str().ok_or(WriteError::Rejected)?;let counter=format!("dailyMapType{typ}Times");
            tx.execute("INSERT INTO task_counters VALUES(?1,?2,?3,?4) ON CONFLICT(player,name,period) DO UPDATE SET value=value+excluded.value",rusqlite::params![player_id,counter,day,count])?;
        }
        if action == "receiveBmapAward" {
            tx.execute(
                "INSERT INTO audit(created,action,detail) VALUES(?1,'bmap_box',?2)",
                rusqlite::params![
                    now / 1000,
                    json!({"player":player_id,"bmap":args.get("bmapId"),"star":args.get("star")})
                        .to_string()
                ],
            )?;
        }
        tasks
            .refresh_from_db(tx, &rewards.entities, p, now)
            .map_err(|_| WriteError::Rejected)?;
        state::delta(&before, p, route, temp).map_err(|_| WriteError::Rejected)
    });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể nhận thưởng hoặc mua lượt ải"}))
}

// Test harness only: combat replay and endSmap are not implemented.
fn experimental_begin_smap_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    actions: &MapActions,
    combat: &CombatInputs,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use rand::Rng;
    use rusqlite::OptionalExtension;
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}
  state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let row:Option<(String,i64)>=tx.query_row("SELECT data,expires FROM adventure_runs WHERE player=?1",[player_id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
  let prior=match row{Some((data,expires))=>Some(json!({"data":serde_json::from_str::<Value>(&data).map_err(|_|WriteError::Rejected)?,"expires":expires})),None=>None};
  let mut rng=rand::rngs::OsRng;let outcome=actions.begin_with(rewards,combat,p,args,prior.as_ref(),now,&mut |n|rng.gen_range(0..n)).map_err(|_|WriteError::Rejected)?;
  if outcome["reuse"]!=true{
   if outcome["abandoned"]==true{let old=prior.as_ref().ok_or(WriteError::Rejected)?;tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'abandon_smap',?2)",rusqlite::params![now/1000,json!({"player":player_id,"smap":old["data"]["smapId"]}).to_string()])?;}
   let run=&outcome["run"];tx.execute("INSERT INTO adventure_runs(player,data,expires) VALUES(?1,?2,?3) ON CONFLICT(player) DO UPDATE SET data=excluded.data,expires=excluded.expires",rusqlite::params![player_id,run.to_string(),now/1000+900])?;
   tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'begin_smap',?2)",rusqlite::params![now/1000,json!({"player":player_id,"smap":run["smapId"]}).to_string()])?;
  }
  let temp=outcome["temp"].as_object().cloned().ok_or(WriteError::Rejected)?;
  state::delta(&before,p,route,temp).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Không thể bắt đầu ải"}))
}

// Losses only. Winning outcomes remain unavailable until a Rust replay engine verifies them.
fn experimental_end_smap_loss_rpc(
    path: &std::path::Path,
    rewards: &Rewards,
    tasks: &Tasks,
    actions: &MapActions,
    combat: &CombatInputs,
    account: i64,
    player_id: i64,
    route: &str,
    args: &serde_json::Map<String, Value>,
) -> Value {
    use rusqlite::OptionalExtension;
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_millis() as i64,
        Err(_) => return json!({"code":500,"msg":"Thời gian không hợp lệ"}),
    };
    let mut db = match ProfileStore::open(path) {
        Ok(v) => v,
        Err(_) => return json!({"code":500,"msg":"Không thể mở dữ liệu"}),
    };
    let result=db.mutate(account,now/1000,|tx,p|{
  if p["id"].as_i64()!=Some(player_id){return Err(WriteError::Rejected)}
  state::refresh_time(p,now).map_err(|_|WriteError::Rejected)?;crate::daily_vouchers::refresh(&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;tasks.refresh_from_db(tx,&rewards.entities,p,now).map_err(|_|WriteError::Rejected)?;
  let before=p.clone();let row:Option<(String,i64)>=tx.query_row("SELECT data,expires FROM adventure_runs WHERE player=?1",[player_id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
  let (data,expires)=row.ok_or(WriteError::Rejected)?;let run:Value=serde_json::from_str(&data)?;
  let verified=actions.prepare_finish(rewards,combat,p,args,&run,expires,now).map_err(|_|WriteError::Rejected)?;
  if verified["star"]!=0{return Err(WriteError::Rejected)}
  if tx.execute("DELETE FROM adventure_runs WHERE player=?1 AND data=?2",rusqlite::params![player_id,data])?!=1{return Err(WriteError::Rejected)}
  tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'end_smap',?2)",rusqlite::params![now/1000,json!({"player":player_id,"smap":run["smapId"],"star":0,"verificationMs":0,"prefetched":false}).to_string()])?;
  state::delta(&before,p,route,serde_json::Map::from_iter([("entityCountMap".into(),json!({})),("star".into(),json!(0))])).map_err(|_|WriteError::Rejected)
 });
    result.unwrap_or_else(|_| json!({"code":500,"msg":"Trận chưa được xác minh"}))
}
