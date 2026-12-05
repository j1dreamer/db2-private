# Rust migration: protocol component

This crate implements and tests the game client's Pomelo framing and read-only access to existing SQLite profiles. It is **not a
running backend**: authentication, SQLite state, game routes, combat, scheduler,
notifications, HTTP and admin APIs remain in the Python server. Do not deploy
it as a replacement. Future ports must preserve transactional game state and
compare outcomes against the existing server with replay and persistence tests.

Run `cargo test` to verify framing before integrating it into a Rust backend.
