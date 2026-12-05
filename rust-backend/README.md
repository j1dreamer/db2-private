# Rust migration (not production ready)

The Rust code contains the Pomelo codec, a SQLite profile reader and transactional writer,
account/session compatibility and a local-only experimental HTTP/WebSocket
harness. This is not a playable backend. The harness only implements account
registration/login, handshake, gateway, connector authentication and listing
existing characters. All gameplay, administration, profile creation, combat,
events and scheduler are unimplemented. It deliberately fails closed for all
unported routes and will not bind to a public interface.

Run `cargo test`. For isolated development only, create a disposable database
with the existing account/player schema and run:

```
DB2_RUST_EXPERIMENTAL=1 DB2_RUST_TEST_DB=/path/to/test.sqlite cargo run --bin experimental
```

Do not point this prototype at production. It is not deployed by the current
VPS updater. See COMPATIBILITY.md for the migration boundary.
