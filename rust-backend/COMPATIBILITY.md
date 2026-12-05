# Migration boundary

The Python production server remains authoritative. Rust currently includes
Pomelo framing, account/session compatibility, SQLite profile reads and transactional writes,
response deltas, day/week reset logic, resource deductions, inventory insertion
including capsule and star-sign rolls, reward descriptions and nested drop pools, static table loading
(excluding the dynamic smap extension), level-one character construction, and a local-only network harness. The
harness can authenticate and list existing characters. It does not create or
modify characters, execute gameplay, run combat, serve admin APIs or process
background jobs. Do not deploy it as a replacement.

A complete port must retain the current client protocol, all 342 route
contracts, SQLite transactions and migrations, scheduler, item and economy
rules, events, administration, and deterministic combat replay. Each ported
route needs differential tests against the Python implementation, including
success, failure, retry, concurrent actions and restart persistence. It must be
benchmarked using representative profiles and verified on an isolated copy of
production data before changing the VPS startup command.
