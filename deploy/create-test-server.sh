#!/usr/bin/env bash
# Create an isolated test instance and take a one-time consistent DB snapshot.
set -Eeuo pipefail
umask 077
if (( EUID != 0 )); then exec sudo bash "$0" "$@"; fi
host=${1:-test.db2.teck.io.vn}
python3 - "$host" <<'PY'
import re,sys
h=sys.argv[1].lower()
if len(h)>253 or '.' not in h or not all(re.fullmatch(r'[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?',p) for p in h.split('.')):
 raise SystemExit('Dùng hostname DNS đầy đủ, không kèm URL, cổng hoặc đường dẫn.')
PY
base=/opt/db2-test
data=/var/lib/db2-test
[[ -L /opt/db2/app && -d /var/lib/db2 && -f /var/lib/db2/game.sqlite3 ]] || { echo 'Không tìm thấy DB2 live đang chạy dưới /opt/db2/app và /var/lib/db2.' >&2; exit 1; }
[[ ! -e $base && ! -e $data ]] || { echo 'Server test đã có dữ liệu/cấu hình; script dừng để không ghi đè.' >&2; exit 1; }
[[ ! -e /etc/db2-test && ! -e /etc/systemd/system/db2-test.service && ! -e /etc/caddy/db2-test.caddy ]] || { echo 'Đã có cấu hình test; script dừng để tránh ghi đè.' >&2; exit 1; }
[[ -d /run/systemd/system && -f /etc/caddy/Caddyfile && -f /etc/db2/public-admin-login.json ]] || { echo 'Cần VPS đã cài DB2 Public HTTPS và Caddy.' >&2; exit 1; }
command -v caddy >/dev/null && command -v htpasswd >/dev/null || { echo 'Thiếu Caddy hoặc htpasswd.' >&2; exit 1; }
id db2 >/dev/null
cleanup(){
 rc=$?
 if ((rc)); then
  systemctl disable --now db2-test >/dev/null 2>&1 || true
  sed -i '\|^import /etc/caddy/db2-test.caddy$|d' /etc/caddy/Caddyfile 2>/dev/null || true
  rm -f /etc/systemd/system/db2-test.service /etc/caddy/db2-test.caddy
  rm -rf /etc/db2-test "$base" "$data"
  systemctl daemon-reload >/dev/null 2>&1 || true
  caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile >/dev/null 2>&1 && systemctl reload caddy >/dev/null 2>&1 || true
 fi
}
trap cleanup EXIT
live=$(readlink -f /opt/db2/app)
[[ -x $live/.venv/bin/python && -f $live/tools/public_proxy.py ]] || { echo 'Bản DB2 live thiếu runtime hoặc proxy helper.' >&2; exit 1; }
install -d -m 755 "$base/releases" "$base/backups"
install -d -m 700 -o db2 -g db2 "$data"
install -d -m 700 /etc/db2-test
new="$base/releases/initial-$(date +%Y%m%d-%H%M%S)"
mkdir "$new"
cp -a "$live/." "$new/"
chown -R db2:db2 "$base" "$data"
# SQLite backup API includes committed WAL data and leaves the live DB untouched.
python3 - /var/lib/db2/game.sqlite3 "$data/game.sqlite3" <<'PY'
import sqlite3,sys
src=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True,timeout=30)
dst=sqlite3.connect(sys.argv[2],timeout=30)
src.backup(dst,pages=256,sleep=.05)
dst.execute('PRAGMA integrity_check')
assert dst.execute('PRAGMA integrity_check').fetchone()[0]=='ok'
dst.close();src.close()
PY
chown db2:db2 "$data/game.sqlite3"; chmod 600 "$data/game.sqlite3"
# Use a fresh admin token and separate edge credentials for the test instance.
python3 - "$data/admin-token" /etc/db2-test/public-admin-login.json <<'PY'
import json,os,secrets,sys
for path,value in ((sys.argv[1],secrets.token_urlsafe(32)),(sys.argv[2],{'username':'db2test','password':secrets.token_urlsafe(32)})):
 fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
 with os.fdopen(fd,'w') as f:json.dump(value,f) if isinstance(value,dict) else f.write(value)
PY
node=$(sed -n 's/^DB2_NODE=//p' /etc/db2/server.env | head -1)
[[ -n $node ]] || node=$(command -v node)
printf 'DB2_NODE=%s\nDB2_TRUST_LOCAL_PROXY=1\nDB2_ADMIN_NETWORKS=127.0.0.0/8,::1/128\nPATH=%s:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\n' "$node" "$(dirname "$node")" >/etc/db2-test/server.env
chmod 600 /etc/db2-test/server.env
cat >/etc/systemd/system/db2-test.service <<'UNIT'
[Unit]
Description=DB2 isolated test game server
Wants=network-online.target
After=network-online.target caddy.service

[Service]
Type=simple
User=db2
Group=db2
WorkingDirectory=/opt/db2-test/app
EnvironmentFile=/etc/db2-test/server.env
Environment=PYTHONDONTWRITEBYTECODE=1
Environment=PYTHONUNBUFFERED=1
ExecStart=/opt/db2-test/app/.venv/bin/python -m server.app --bind 127.0.0.1 --public-host auto --port 20004 --data /var/lib/db2-test
Restart=on-failure
RestartSec=5
TimeoutStopSec=45
StateDirectory=db2-test
StateDirectoryMode=0700
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true

[Install]
WantedBy=multi-user.target
UNIT
printf '\n# DB2 isolated test hostname\nimport /etc/caddy/db2-test.caddy\n' >>/etc/caddy/Caddyfile
python3 - "$host" "$new" /etc/db2-test/public-admin-login.json /etc/caddy/db2-test.caddy <<'PY'
import json,subprocess,sys
sys.path.insert(0,sys.argv[2]);from tools.public_proxy import caddyfile
login=json.load(open(sys.argv[3]));proc=subprocess.run(['htpasswd','-niBC','10',login['username']],input=login['password']+'\n',text=True,capture_output=True,check=True)
hash=proc.stdout.strip().split(':',1)[1];version=subprocess.check_output(['caddy','version'],text=True).split()[0].lstrip('v').split('.')
legacy=tuple(map(int,version[:2]))<(2,8)
open(sys.argv[4],'w').write(caddyfile(sys.argv[1],sys.argv[1],login['username'],hash,legacy=legacy,backend_port=20004))
PY
chmod 640 /etc/caddy/db2-test.caddy; chown root:caddy /etc/caddy/db2-test.caddy
if ! caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile; then
 sed -i '\|^import /etc/caddy/db2-test.caddy$|d' /etc/caddy/Caddyfile
 rm -f /etc/systemd/system/db2-test.service /etc/caddy/db2-test.caddy /etc/db2-test/server.env /etc/db2-test/public-admin-login.json "$data/admin-token" "$data/game.sqlite3"
 rm -rf "$base"
 exit 1
fi
ln -sfn "$new" "$base/app"
systemctl daemon-reload
systemctl enable --now db2-test
systemctl reload caddy
healthy=0
for attempt in {1..30}; do if curl -fsS --max-time 3 http://127.0.0.1:20004/health -o /tmp/db2-test-health.json; then healthy=1; break; fi; sleep 1; done
if (( ! healthy )); then journalctl -u db2-test -n 50 --no-pager; exit 1; fi
rm -f /tmp/db2-test-health.json
trap - EXIT
printf '\nTest game: https://%s\nTest admin: https://%s/admin\n' "$host" "$host"
echo 'DNS A/AAAA của hostname test phải trỏ cùng VPS; Caddy đã được cấu hình nhưng production site không đổi.'
echo 'Test admin edge login: sudo cat /etc/db2-test/public-admin-login.json'
echo 'Test app token: sudo cat /var/lib/db2-test/admin-token'
echo 'Database snapshot: /var/lib/db2-test/game.sqlite3 (tách biệt; không đồng bộ tiếp với live).'
echo 'Health: curl -fsS http://127.0.0.1:20004/health'
