# DB2 test instance

The VPS can host a separate test instance alongside production. The one-time setup takes a consistent SQLite snapshot of `/var/lib/db2/game.sqlite3` into `/var/lib/db2-test/game.sqlite3`; this clones accounts, profiles, event setup, scores, purchases, and the rest of the game database at that moment. It does not keep syncing later changes. Test runtime code is copied to `/opt/db2-test`, the service is `db2-test` on loopback port `20004`, and its admin token and HTTPS login are newly generated. Production stays on `/opt/db2`, `/var/lib/db2`, `db2.service`, and port `20003`.

## One-time setup

Point DNS A/AAAA for `test.db2.teck.io.vn` to the same VPS, then run on the VPS:

```sh
curl -fsSL https://raw.githubusercontent.com/j1dreamer/db2-private/eng-sp-sss/deploy/create-test-server.sh | sudo bash -s -- test.db2.teck.io.vn
```

The script refuses to overwrite an existing test instance. It requires the production DB2 HTTPS setup and Caddy, snapshots SQLite using its online backup API, validates the new Caddy route, and then starts only `db2-test`. Production Caddy site settings and its data directory are retained. If using another hostname, pass it instead and point its DNS at the VPS first.

Game endpoint for APK/IPA: `https://test.db2.teck.io.vn`. Test administration: `https://test.db2.teck.io.vn/admin`. Edge credentials: `sudo cat /etc/db2-test/public-admin-login.json`; app token: `sudo cat /var/lib/db2-test/admin-token`.

## Updating the test server

After code is pushed to `eng-sp-sss`, run:

```sh
curl -fsSL https://raw.githubusercontent.com/j1dreamer/db2-private/eng-sp-sss/deploy/update-test-vps.sh | bash
```

This updater creates an isolated release and backup under `/opt/db2-test`, switches only its `/opt/db2-test/app` link, and restarts only `db2-test`. It does not write production code/data, stop `db2.service`, or reseed the test database. On a failed health check, it restores the prior test release and test database snapshot. App changes still run normal migrations against the **test copy**; they do not affect production.

Check status/logs with `sudo systemctl status db2-test` and `sudo journalctl -u db2-test -n 80 --no-pager`. Test server data is independent after the initial snapshot; an intentional reseed should be done manually with both instances stopped and a fresh SQLite online backup.
