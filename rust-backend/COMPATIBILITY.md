# Migration boundary

The Python production server remains authoritative. Rust currently includes
Pomelo framing, account/session compatibility, SQLite profile reads and transactional writes,
response deltas, day/week reset logic, resource deductions, inventory insertion
including capsule and star-sign rolls, reward descriptions and nested drop pools, static table loading
(excluding the dynamic smap extension), level-one character construction, and a local-only network harness. The
harness can authenticate, list and enter existing characters, and exercise box
RPCs. It does not create player profiles, run combat, serve admin APIs or process
background jobs. Do not deploy it as a replacement.

The reward-grant component supports currencies, player experience, VIP,
inventory items, new heroes with initial progression, and conversion of
duplicate heroes into fragments. Equipped and upgraded hero recalculation,
the soul upgrade, awakening, star/breakthrough, skill upgrade and training RPCs are available in
the harness, as are hero experience and evolution-equipment actions. Bulk five-star
preview and execution, hero reset, and role/skill evolution are also available. Mixed batches roll back if
any reward cannot be handled.
Equip, unequip, equip-all and unequip-all actions for supported gear types are
available in the harness.
Ordinary and selectable box operations are exposed through the local-only
harness after the standard player entry request. Entry includes timestamps,
chat history, daily counters and task-chain refresh. Task and activity-point
claim RPCs are available in the same isolated harness, including editable
daily rewards. The use-item test RPC supports boxes, consumables and cosmetics;
bulk box opening and honour rewards are also connected to the harness.
Artifact and fruit star upgrades and rate boosts are connected in the harness,
with resource consumption and the 100% rate cap checked in one transaction.
Hero, stone, artifact, fruit, and ship fragment composition are also available
in the harness with the corresponding task counters. Ship level, star and skill
upgrades are supported in the harness.
Capsule reset, save and composition, and star-sign upgrade and decomposition,
are supported in the harness, along with validated inventory sales.
Mailbox reading and reward claims, and transactional sending, are available in the harness. The local harness delivers onNewMail and onChat notifications to connected sessions.
World, guild, and cross-server chat history and sends are connected, including channel scope, rate limits, message validation, VIP/level gating, and durable notification delivery. Online-time accrual is also connected through `incOnlineTime`.
`top50` and `arenaTop50` now read persisted player progress and arena scores through a read-only Rust route.
Player rename, including free first rename and Unicode-aware uniqueness, is available in the harness.
Daily and pass voucher refresh is included on player entry and supported game RPCs. Gift-code redemption and pass activation are available in the harness.
The activity-point, weekly login, VIP, Dreamland mission, card, save-gem, selectable and recurring-reward panels and their configured reward claims are supported in the harness. The recurring refresh RPC only rebuilds these panels; other activity panels and claim types remain unported.
Custom-event schedule windows, progress, panels and tier claims are connected in the harness, including mixed-batch rollback and claim history. Built-in and custom event icon and lobby visibility settings are also refreshed.
Dreamland board refresh, rotating pools, dice draws and the linked dice-shop panel are connected in the harness, including managed event progress, per-day shop limits and transactional reward delivery.
The five configurable eight-slot event wheels are connected in the harness, including single-use local boosts and non-repeating paid-wheel slots.
SP wish banners, weighted draws, pity, purchases, reward claims and pass catch-up are connected in the harness. The experimental scheduler settles completed SP rankings transactionally.
Daily activity-point and weekly login catch-up are supported; SP battle-pass catch-up remains unported.
Star Sign and the Frieza, X7 Black Goku and Goku Saiyan score draws and milestone rewards are available in the harness with editable pools, persisted period progress and recruitment score recording. The experimental harness runs one-time existing-player score backfill before periodically settling recruitment rankings with transactional mailbox delivery.
The commerce catalog refresh (`topUpGoodsList`), standard exchange, exchange2/exchange4 catalogs, private ticket/resource exchanges, guild/Dreamland exchange-map purchases and SP-banner exchange are available in the harness, including banner-specific limits, recent-SP title rows, web edits and per-period counters. Remaining commerce RPCs are not ported.
Base private goods, card catalogs and event offer shops are available in the harness. SP banner goods remain unported and fail closed.
Event offer selection, recruitment-linked default shops, purchases, free claims, rotation and limits are available in the harness. Supported offer and activity claims can be combined atomically; other activity types remain unported.
Standard shop purchases, explicit refreshes and entry-time stock rotation are connected, including stored economy edits, weighted selection, refresh fees, currency checks, VIP/level gates, limited stock, reward grants and purchase audit. Sales remain consumed if an admin changes stock settings within the same time slot.
Other profile refreshes, offline automation, and other inventory operations are
not ported, so these test RPCs are not production-ready.

A complete port must retain the current client protocol, all 342 route
contracts, SQLite transactions and migrations, scheduler, item and economy
rules, events, administration, and deterministic combat replay. Each ported
route needs differential tests against the Python implementation, including
success, failure, retry, concurrent actions and restart persistence. It must be
benchmarked using representative profiles and verified on an isolated copy of
production data before changing the VPS startup command.
