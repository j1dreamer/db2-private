"""Compare task activity web overrides with the existing live-ops handler."""
import copy,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import liveops
rng=random.Random(247);cases=[]
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);seconds=now//1000;cfg={'enabled':rng.choice((True,False)),'description':rng.choice(('', 'Quà mới'))}
 if rng.choice((True,False)):
  start=seconds-rng.randrange(0,10)*86400;cfg.update(start=start,end=start+3600,repeat=rng.choice(('none','daily','weekly')),until=rng.choice((0,seconds+10000,seconds-10000)))
 if rng.choice((True,False)):cfg['rewards']=[[{'entityId':351,'count':2,'extra':{'id':90000010}}],[{'entityId':105501,'count':1,'extra':{'star':3}}]]
 if rng.choice((True,False)):cfg['tierNeeds']=[{'taskActivePoint':rng.randrange(101)} for _ in range(5)]
 reach={'taskActivePoint':rng.randrange(101)};rows=[{'dropListDesc':f'old{i}','needMap':{'taskActivePoint':(i+1)*20},'status':rng.choice((1,2,3)),'desc':''} for i in range(5)]
 player={'activity':{'map':{'task_active':{'name':'task_active','desc':'Nhiệm vụ năng động','start_time':1,'end_time':2,'reachMap':reach,'rewards':rows}},'dream':{'activityItem':{}}},'privateActivities':{}}
 cases.append({'now':now,'config':cfg,'player':player})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);cfg=c['config'];seconds=c['now']/1000
 def configured(_store,name):return cfg if name=='task_active' else {}
 def is_open(store,name,now=None):
  v=configured(store,name);return v.get('enabled',True) and ('start' not in v or liveops.window(v,now)['active'])
 with patch.object(liveops,'configured',configured),patch.object(liveops,'is_open',is_open),patch.object(liveops,'apply_custom',lambda *args:None),patch.object(liveops.time,'time',lambda:seconds):liveops.apply(None,p)
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'web activity configuration cases')
