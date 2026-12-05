//! Isolated migration harness, deliberately missing game and admin routes.
//! Never bind this experimental server to a public address.
use crate::{
    auth::{AccountStore, AuthError},
    package, packages, request, response,
    storage::ProfileReader,
};
use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    response::IntoResponse,
    routing::{get, post},
    Form, Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf};

#[derive(Clone)]
pub struct AppState {
    pub database: PathBuf,
    pub host: String,
    pub port: u16,
}
#[derive(Deserialize)]
struct Credentials {
    name: String,
    password: String,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(upgrade))
        .route("/health", get(health))
        .route("/user/register", post(register))
        .route("/user/login", post(login))
        .route("/user/serverInfo", get(servers).post(servers))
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
async fn upgrade(State(s): State<AppState>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.max_message_size(256 * 1024)
        .on_upgrade(move |socket| connection(socket, s))
}
async fn connection(mut socket: WebSocket, state: AppState) {
    let mut handshake = false;
    let mut acked = false;
    let mut uid = None;
    let mut recent: HashMap<u64, (Vec<u8>, Vec<u8>)> = HashMap::new();
    while let Some(Ok(message)) = socket.recv().await {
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
                        _ if uid.is_none() => json!({"code":500,"msg":"Chưa đăng nhập"}),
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
