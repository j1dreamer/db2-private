#!/usr/bin/env bash
# Update an existing DB2 managed VPS without replacing its configuration.
set -Eeuo pipefail
REF=b248aef759e87f1aaf3e1add1730ec068905bfcc
REPO=j1dreamer/db2-private
command -v curl >/dev/null || { echo 'Thiếu curl.' >&2; exit 1; }
command -v python3 >/dev/null || { echo 'Thiếu python3.' >&2; exit 1; }
work=$(mktemp -d /tmp/db2-update.XXXXXX)
trap 'rm -rf "$work"' EXIT
mkdir "$work/source"
printf 'Đang tải bản %s...\n' "$REF"
curl -fL --retry 3 "https://codeload.github.com/$REPO/tar.gz/$REF" -o "$work/source.tar.gz"
tar -xzf "$work/source.tar.gz" --strip-components=1 -C "$work/source"
if (( EUID == 0 )); then ROOT=(bash); else ROOT=(sudo bash); fi
"${ROOT[@]}" -s -- "$work/source" "$REF" <<'ROOT_SCRIPT'
set -Eeuo pipefail
umask 077
source_dir=$1
ref=$2
base=/opt/db2
[[ -L "$base/app" && -d /var/lib/db2 && -f /etc/db2/server.env ]] || { echo 'Không thấy bản cài DB2 quản lý tại /opt/db2/app; dừng an toàn.' >&2; exit 1; }
previous=$(readlink -f "$base/app")
[[ -d "$previous" ]] || { echo 'Liên kết bản cài cũ không hợp lệ.' >&2; exit 1; }
for path in server web tables client draft-studio deploy requirements.txt analysis/route-coverage.json tools/public_proxy.py; do
 [[ -e "$source_dir/$path" ]] || { echo "Thiếu file: $path" >&2; exit 1; }
done
# Validate the data catalog before stopping the running service.
python3 - "$source_dir" <<'PY_CHECK'
import json, pathlib, sys
root = pathlib.Path(sys.argv[1])
for name in ('tables/adminLabels.json', 'tables/localization/vi.merged.json', 'tables/localization/vi.provenance.json'):
    path = root / name
    try:
        with path.open(encoding='utf-8') as source:
            json.load(source)
    except (OSError, ValueError) as error:
        raise SystemExit(f'Dữ liệu {name} bị lỗi; dừng trước khi đổi phiên bản: {error}')
PY_CHECK
mkdir -p "$base/releases" "$base/backups"
new=$(mktemp -d "$base/releases/${ref:0:8}-XXXXXXXX")
for path in server web tables client draft-studio deploy; do cp -a "$source_dir/$path" "$new/"; done
mkdir "$new/analysis" "$new/tools"
cp -a "$source_dir/analysis/route-coverage.json" "$new/analysis/"
cp -a "$source_dir/tools/public_proxy.py" "$new/tools/"
cp -a "$source_dir/requirements.txt" "$new/"
python3 -m venv "$new/.venv"
"$new/.venv/bin/pip" install -r "$new/requirements.txt"
chmod -R a+rX "$new"
old_active=0
switched=0
finish(){
 rc=$?
 if ((rc)); then
  echo 'Cập nhật thất bại; đang khôi phục ứng dụng cũ.' >&2
  if ((switched)); then systemctl stop db2 || true; ln -sfn "$previous" "$base/app"; fi
  if ((old_active)); then systemctl start db2 || true; fi
 fi
}
trap finish EXIT
if systemctl is-active --quiet db2; then old_active=1; systemctl stop db2; fi
backup=$(mktemp -d "$base/backups/pre-update-XXXXXXXX")
cp -a /var/lib/db2 "$backup/data"
cp -a /etc/db2/server.env "$backup/server.env"
ln -sfn "$new" "$base/app"
switched=1
systemctl start db2
bind=$(awk -F= '$1=="DB2_BIND" {print substr($0,index($0,"=")+1);exit}' /etc/db2/server.env)
bind=${bind:-127.0.0.1}
[[ "$bind" != 0.0.0.0 && "$bind" != :: ]] || bind=127.0.0.1
healthy=0
for attempt in {1..30}; do
 if curl -fsS --max-time 3 "http://$bind:20003/health" -o "$new/.health-check.json" 2>/dev/null; then healthy=1; break; fi
 sleep 1
done
if (( ! healthy )); then journalctl -u db2 -n 40 --no-pager; exit 1; fi
python3 - "$new/.health-check.json" <<'PY'
import json,sys
with open(sys.argv[1]) as f:h=json.load(f)
if h.get('status')!='ok' or not h.get('combat',{}).get('available'):raise SystemExit('Kiểm tra server thất bại: '+str(h))
PY
rm -f "$new/.health-check.json"
switched=0
trap - EXIT
printf '\nĐã cập nhật %s. Sao lưu: %s\n' "$ref" "$backup"
systemctl status db2 --no-pager -l || true
ROOT_SCRIPT
