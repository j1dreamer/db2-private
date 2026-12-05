//! Local-only integration test of the incomplete Rust network harness.
use db2_protocol::{
    auth::AccountStore,
    network::{router, AppState},
    package, packages,
};
use futures_util::{SinkExt, StreamExt};
use rusqlite::Connection;
use serde_json::{json, Value};
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[tokio::test]
async fn authenticated_connector_and_unported_route_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("game.sqlite3");
    {
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE accounts(id INTEGER PRIMARY KEY,name TEXT UNIQUE NOT NULL,salt TEXT NOT NULL,password TEXT NOT NULL);CREATE TABLE sessions(token TEXT PRIMARY KEY,account INTEGER REFERENCES accounts(id),expires INTEGER NOT NULL);CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL);").unwrap();
        db.execute(
            "INSERT INTO players VALUES(1,1,?1)",
            [r#"{"id":1,"name":"Rồng Thần"}"#],
        )
        .unwrap();
    }
    let db = AccountStore::open(&path).unwrap();
    db.register("tester", "password").unwrap();
    let (_, token) = db.login("tester", "password").unwrap().unwrap();
    drop(db);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            router(AppState {
                database: path,
                host: addr.ip().to_string(),
                port: addr.port(),
                rewards: None,
                tasks: None,
                claims: None,
                drops: None,
                crafting: None,
                ships: None,
                souls: None,
                awakening: None,
                training: None,
                stars: None,
                team_equipment: None,
                evolution: None,
                gear: None,
                player_ops: None,
                combat_inputs: None,
                endless_sweep: None,
                map_actions: None,
                friendships: None,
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
    let first = ws.next().await.unwrap().unwrap().into_data();
    assert_eq!(packages(&first).unwrap()[0].0, 1);
    ws.send(Message::Binary(package(2, b"").unwrap().into()))
        .await
        .unwrap();
    let ack = ws.next().await.unwrap().unwrap().into_data();
    assert_eq!(ack, package(3, b"").unwrap());
    async fn call(
        ws: &mut tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        id: u8,
        route: &str,
        body: Value,
    ) -> Value {
        let mut req = vec![0, id, route.len() as u8];
        req.extend_from_slice(route.as_bytes());
        req.extend(serde_json::to_vec(&body).unwrap());
        ws.send(Message::Binary(package(4, &req).unwrap().into()))
            .await
            .unwrap();
        let frame = ws.next().await.unwrap().unwrap().into_data();
        let packets = packages(&frame).unwrap();
        let msg = packets[0].1;
        assert_eq!(&msg[..2], &[4, id]);
        serde_json::from_slice(&msg[2..]).unwrap()
    }
    assert_eq!(
        call(
            &mut ws,
            1,
            "connector.entryHandler.entry",
            json!({"token":token,"serverId":1})
        )
        .await["code"],
        200
    );
    assert_eq!(
        call(&mut ws, 2, "connector.playerHandler.getPlayers", json!({})).await["players"][0]
            ["name"],
        "Rồng Thần"
    );
    let unported = call(&mut ws, 3, "logic.teamHandler.soulRole", json!({})).await;
    assert_eq!(unported["code"], 500);
    assert_eq!(unported["msg"], "Chưa chọn nhân vật");
    ws.close(None).await.unwrap();
    task.abort();
}
