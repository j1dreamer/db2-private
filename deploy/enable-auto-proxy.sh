#!/usr/bin/env bash
# Add the authenticated player auto-adventure endpoint to the existing DB2 Caddy allowlist.
set -Eeuo pipefail
if (( EUID != 0 )); then exec sudo bash "$0" "$@"; fi
config=/etc/caddy/db2.caddy
[[ -f $config ]] || { echo 'Không tìm thấy /etc/caddy/db2.caddy; giữ nguyên proxy.' >&2; exit 1; }
work=$(mktemp -d /tmp/db2-proxy.XXXXXX)
trap 'rm -rf "$work"' EXIT
cp -a "$config" "$work/original"
python3 - "$config" "$work/new" <<'PY'
import pathlib,sys
source=pathlib.Path(sys.argv[1]).read_text()
lines=source.splitlines(keepends=True);matched=0
for index,line in enumerate(lines):
 if '@game path ' not in line:continue
 matched+=1
 if '/user/autoAdventure' not in line:
  if '/user/reportClientError' not in line:raise SystemExit('Không nhận diện được allowlist game; giữ nguyên proxy.')
  lines[index]=line.replace('/user/reportClientError','/user/reportClientError /user/autoAdventure',1)
if not matched:raise SystemExit('Không tìm thấy allowlist game; giữ nguyên proxy.')
pathlib.Path(sys.argv[2]).write_text(''.join(lines))
PY
caddy validate --config "$work/new" --adapter caddyfile
backup="/etc/caddy/db2.caddy.backup-auto-$(date +%Y%m%d-%H%M%S)"
cp -a "$config" "$backup"
install -m 640 -o root -g caddy "$work/new" "$config"
if ! systemctl reload caddy; then
 cp -a "$work/original" "$config"
 systemctl reload caddy || true
 echo 'Không reload được Caddy; đã khôi phục cấu hình trước đó.' >&2
 exit 1
fi
printf 'Đã bật API tự đi. Cấu hình cũ: %s\n' "$backup"
