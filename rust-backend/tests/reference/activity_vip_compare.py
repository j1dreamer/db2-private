"""Compare VIP activity and configurable extra tiers with the existing server."""
import copy,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import liveops
from server.activities import event,reward
rng=random.Random(378);cases=[]
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);level=rng.randrange(17);claimed=rng.sample(range(18),rng.randrange(19));cfg={'enabled':rng.choice((True,False)),'description':rng.choice(('', 'VIP mới'))}
 if rng.choice((True,False)):cfg['tierNeeds']=[{'vipLevel':rng.randrange(17)} for _ in range(16)]
 if rng.choice((True,False)):cfg['rewards']=[[{'entityId':121,'count':rng.randrange(1,10),'extra':{}}]]
 if rng.choice((True,False)):cfg['extraTiers']=[{'needMap':{'vipLevel':rng.randrange(17)},'items':[{'entityId':121,'count':3,'extra':{}}]} for _ in range(2)]
 p={'vip':{'level':level},'privateActivities':{'claims':{'upgradeVip':{'lifetime':claimed}}},'activity':{'map':{},'dream':{'activityItem':{}}}}
 cases.append({'now':now,'config':cfg,'player':p})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);level=p['vip']['level'];claimed=p['privateActivities']['claims']['upgradeVip']['lifetime'];reach={'vipLevel':level};specs=[(f'119x1,112x{i*10}',{'vipLevel':i})for i in range(1,17)];panel=event('upgradeVip','upgradeVip',-1,-1,reach,[reward(desc,need,i in claimed,reach)for i,(desc,need)in enumerate(specs)]);panel['privateClaimPeriod']='lifetime';p['activity']['map']['upgradeVip']=panel;cfg=c['config']
 def configured(_store,name):return cfg if name=='upgradeVip' else {}
 def is_open(store,name,now=None):
  v=configured(store,name);return v.get('enabled',True) and ('start' not in v or liveops.window(v,now)['active'])
 with patch.object(liveops,'configured',configured),patch.object(liveops,'is_open',is_open),patch.object(liveops,'apply_custom',lambda *args:None),patch.object(liveops.time,'time',lambda:c['now']/1000):liveops.apply(None,p)
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'configured VIP reward cases')
