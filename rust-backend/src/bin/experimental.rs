//! Local-only development harness. This is not a production backend.
use db2_protocol::network::{router, AppState};
use std::{net::SocketAddr, path::PathBuf};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("DB2_RUST_EXPERIMENTAL").as_deref() != Ok("1") {
        return Err(
            "Set DB2_RUST_EXPERIMENTAL=1 to run this incomplete local-only prototype".into(),
        );
    }
    let path = PathBuf::from(std::env::var("DB2_RUST_TEST_DB")?);
    let canonical = path.canonicalize()?;
    if canonical.starts_with("/var/lib/db2") {
        return Err("Production DB is not allowed in the experimental prototype".into());
    }
    let addr: SocketAddr = std::env::var("DB2_RUST_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    if !addr.ip().is_loopback() {
        return Err("Prototype binds to loopback only".into());
    }
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    eprintln!("EXPERIMENTAL, INCOMPLETE. Do not use for game traffic. Listening on {local}");
    let settlement_db = canonical.clone();
    tokio::spawn(async move {
        loop {
            let path = settlement_db.clone();
            let result = tokio::task::spawn_blocking(
                move || -> Result<(), db2_protocol::storage::WriteError> {
                    let mut conn = rusqlite::Connection::open_with_flags(
                        path,
                        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
                    )?;
                    conn.busy_timeout(std::time::Duration::from_secs(5))?;
                    conn.pragma_update(None, "foreign_keys", "ON")?;
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_err(|_| db2_protocol::storage::WriteError::Rejected)?
                        .as_secs() as i64;
                    db2_protocol::sp_settlement::settle_due(&mut conn, now)?;
                    db2_protocol::recruit_backfill::backfill(
                        &mut conn,
                        now.checked_mul(1000)
                            .ok_or(db2_protocol::storage::WriteError::Rejected)?,
                    )?;
                    db2_protocol::recruit_settlement::settle_due(&mut conn, now)?;
                    Ok(())
                },
            )
            .await;
            if !matches!(result, Ok(Ok(()))) {
                eprintln!("Experimental recruitment settlement failed: {result:?}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
    axum::serve(
        listener,
        router(AppState {
            database: canonical,
            host: local.ip().to_string(),
            port: local.port(),
            friendships: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::friendship::Friendships::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            map_actions: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::map_actions::MapActions::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            endless_sweep: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::endless::EndlessSweep::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            combat_inputs: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::combat_input::CombatInputs::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            player_ops: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::player_ops::PlayerOps::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            gear: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::gear::Gear::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            evolution: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::role_evolution::Evolution::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            team_equipment: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::team_equipment::TeamEquipment::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            stars: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::role_star::RoleStar::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            training: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::training::Training::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            awakening: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::awakening::Awakening::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            souls: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::soul::SoulProgress::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            ships: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| {
                    db2_protocol::ship_upgrade::ShipProgress::load(std::path::Path::new(&p)).ok()
                })
                .map(std::sync::Arc::new),
            crafting: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::crafting::Crafting::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            drops: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::drops::DropTables::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            claims: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::task_claim::Claims::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            tasks: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::tasks::Tasks::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
            rewards: std::env::var("DB2_RUST_TEST_TABLES")
                .ok()
                .and_then(|p| db2_protocol::rewards::Rewards::load(std::path::Path::new(&p)).ok())
                .map(std::sync::Arc::new),
        }),
    )
    .await?;
    Ok(())
}
