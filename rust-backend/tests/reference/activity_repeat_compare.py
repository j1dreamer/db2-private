"""Compare the recurring activity DTO with the original generator (test only)."""
import copy, datetime, json, random, subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]).resolve()))
from server.activities import event, reward
rng = random.Random(612)
cases = []
for _ in range(300):
    now = rng.randint(1_600_000_000_000, 1_900_000_000_000)
    repeat = {str(i): now + rng.choice([-3_600_000, 0, 3_600_000]) for i in (0,1)}
    player = {'buyGoodsTimesMap':{str(i):rng.randrange(3) for i in (1,2)},'privateActivities':{'daily':{'repeat':repeat}},'activity':{'map':{'other':{'name':'other'}}}}
    cases.append({'now':now,'player':player})
proc = subprocess.run([sys.argv[2]], input=''.join(json.dumps(c)+'\n' for c in cases), text=True, capture_output=True, check=True)
lines = proc.stdout.splitlines()
assert len(lines)==len(cases)
for case,line in zip(cases,lines):
    p=copy.deepcopy(case['player']);now=case['now'];local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));start=local.replace(hour=0,minute=0,second=0,microsecond=0);end=start+datetime.timedelta(days=1)
    reach={f'buyGoods_{i}':int(p['buyGoodsTimesMap'].get(str(i),0)>0) for i in (1,2)};reach['nextReceiveWaitTime']=now;repeat=p['privateActivities']['daily']['repeat']
    specs=[('101x10000',{'buyGoods_1':1,'nextReceiveWaitTime':repeat.get('0',0)}),('102x25',{'buyGoods_2':1,'nextReceiveWaitTime':repeat.get('1',0)})]
    p['activity']['map']['endless_reward']=event('endless_reward','repeatReceive',int(start.timestamp()*1000),int(end.timestamp()*1000),reach,[reward(desc,need,False,reach) for desc,need in specs])
    assert json.loads(line)=={'player':p}, (case,json.loads(line),p)
print('Matched',len(cases),'recurring activity DTO cases')
