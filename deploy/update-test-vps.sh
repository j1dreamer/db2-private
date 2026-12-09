#!/usr/bin/env bash
# Deploy the current eng-sp-sss source to the isolated test instance only.
set -Eeuo pipefail
set +H
REF=eng-sp-sss
REPO=j1dreamer/db2-private
command -v curl >/dev/null || { echo 'Thiếu curl.' >&2; exit 1; }
command -v python3 >/dev/null || { echo 'Thiếu python3.' >&2; exit 1; }
work=$(mktemp -d /tmp/db2-test-update.XXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir "$work/source"
printf 'Đang tải bản test từ nhánh %s...\n' "$REF"
curl -fL --retry 3 "https://codeload.github.com/$REPO/tar.gz/$REF" -o "$work/source.tar.gz"
tar -xzf "$work/source.tar.gz" --strip-components=1 -C "$work/source"
if (( EUID == 0 )); then ROOT=(bash); else ROOT=(sudo bash); fi
"${ROOT[@]}" -s -- "$work/source" "$REF" <<'ROOT_SCRIPT'
set -Eeuo pipefail
umask 077
source_dir=$1
ref=$2
base=/opt/db2-test
data=/var/lib/db2-test
[[ -L "$base/app" && -d $data && -f $data/game.sqlite3 && -f /etc/db2-test/server.env ]] || { echo 'Test chưa được khởi tạo; dùng deploy/create-test-server.sh trước.' >&2; exit 1; }
previous=$(readlink -f "$base/app")
[[ -d $previous && -x $previous/.venv/bin/python ]] || { echo 'Bản test hiện tại không hợp lệ.' >&2; exit 1; }
for path in server web tables client draft-studio deploy requirements.txt analysis/route-coverage.json tools/public_proxy.py; do
 [[ -e "$source_dir/$path" ]] || { echo "Thiếu file: $path" >&2; exit 1; }
done
python3 - "$source_dir" <<'PY_CHECK'
import json,pathlib,sys
root=pathlib.Path(sys.argv[1])
for name in ('tables/adminLabels.json','tables/localization/vi.merged.json','tables/localization/vi.provenance.json'):
 with (root/name).open(encoding='utf-8') as f:json.load(f)
PY_CHECK
mkdir -p "$base/releases" "$base/backups"
new=$(mktemp -d "$base/releases/${ref//\//-}-XXXXXXXX")
for path in server web tables client draft-studio deploy; do cp -a "$source_dir/$path" "$new/"; done
mkdir "$new/analysis" "$new/tools"
cp -a "$source_dir/analysis/route-coverage.json" "$new/analysis/"
cp -a "$source_dir/tools/public_proxy.py" "$new/tools/"
cp -a "$source_dir/requirements.txt" "$new/"
python3 -m venv "$new/.venv"
"$new/.venv/bin/pip" install -r "$new/requirements.txt"
chmod -R a+rX "$new";chown -R db2:db2 "$new"
backup=$(mktemp -d "$base/backups/pre-update-XXXXXXXX")
mkdir "$backup/data"
python3 - "$data/game.sqlite3" "$backup/data/game.sqlite3" <<'PY_BACKUP'
import sqlite3,sys
src=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True,timeout=30)
dst=sqlite3.connect(sys.argv[2],timeout=30)
src.backup(dst,pages=256,sleep=.05)
assert dst.execute('PRAGMA integrity_check').fetchone()[0]=='ok'
dst.close();src.close()
PY_BACKUP
cp -a "$data/admin-token" "$backup/data/admin-token"
ln -sfn "$new" "$base/app"
rollback(){
 rc=$?
 if ((rc)); then
  echo 'Cập nhật test lỗi; khôi phục code và dữ liệu test trước đợt này.' >&2
  systemctl stop db2-test || true
  ln -sfn "$previous" "$base/app"
  rm -f "$data/game.sqlite3-wal" "$data/game.sqlite3-shm"
  cp -a "$backup/data/game.sqlite3" "$data/game.sqlite3"
  chown db2:db2 "$data/game.sqlite3";chmod 600 "$data/game.sqlite3"
  chown -R db2:db2 "$data"
  systemctl start db2-test || true
 fi
}
trap rollback EXIT
systemctl restart db2-test
healthy=0
for attempt in {1..30}; do
 if curl -fsS --max-time 3 http://127.0.0.1:20004/health -o "$new/.health-check.json" 2>/dev/null; then healthy=1; break; fi
 sleep 1
done
if (( ! healthy )); then journalctl -u db2-test -n 50 --no-pager; exit 1; fi
python3 - "$new/.health-check.json" <<'PY'
import json,sys
h=json.load(open(sys.argv[1]));assert h.get('status')=='ok' and h.get('combat',{}).get('available'),h
PY
rm -f "$new/.health-check.json"
trap - EXIT
printf '\nĐã cập nhật riêng test: %s. Sao lưu test: %s\n' "$ref" "$backup"
systemctl status db2-test --no-pager -l || true
ROOT_SCRIPT
