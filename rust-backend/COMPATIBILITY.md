# Migration boundary

The Python production server remains authoritative. The Rust crate currently
covers Pomelo framing and read-only decoding of the existing `players` table.
It does not accept client connections, authenticate accounts, write player
state, execute a game route, run combat, serve admin APIs, or process timers.
Do not deploy it as a replacement.

A complete port must retain the current client protocol, all 342 route
contracts, SQLite transactions and migrations, scheduler, item and economy
rules, events, administration, and deterministic combat replay. Each ported
route needs differential tests against the Python implementation, including
success, failure, retry, concurrent actions and restart persistence. It must be
benchmarked using representative profiles and verified on an isolated copy of
production data before changing the VPS startup command.
