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
