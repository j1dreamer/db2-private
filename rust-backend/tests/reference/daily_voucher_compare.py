"""Compare Rust daily voucher refresh with the existing server (test only)."""
import copy, json, subprocess, sys
from pathlib import Path
root = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(root))
from server import daily_vouchers, inventory
now = 1_800_000_000_000
inventory.time.time = lambda: now / 1000
day = '2027-01-15'
base = {'privateDay': day, 'bag': {'lastIdx': 0, 'items': {}}}
cases = []
for daily in (False, True):
    for pass_active in (False, True):
        for claimed in (False, True):
            p = copy.deepcopy(base)
            if daily: p['privateDailyVoucherDay'] = day
            if claimed: p['privateVoucherPassDay'] = day
            p['privateVoucherPassUntil'] = now // 1000 + (86400 if pass_active else -1)
            cases.append({'player':p, 'now':now})
run = subprocess.run([sys.argv[2], str(root / 'tables')], input=''.join(json.dumps(c)+'\n' for c in cases), text=True, capture_output=True, check=True)
lines = run.stdout.splitlines()
assert len(lines) == len(cases)
for case, line in zip(cases, lines):
    player = copy.deepcopy(case['player'])
    daily_vouchers.refresh(player)
    expected = sum(i['count'] for i in player['bag']['items'].values() if i['kindId'] == 1)
    assert json.loads(line) == {'player':player,'added':expected}, (case, json.loads(line), player)
print('Matched', len(cases), 'daily and pass voucher cases')
