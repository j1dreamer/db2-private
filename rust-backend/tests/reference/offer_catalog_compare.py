"""Compare recruitment-linked shop resolution to the existing server."""
import copy,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import liveops,offer_shops
rng=random.Random(692);cases=[]
for _ in range(250):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);stored=[]
 for i in range(rng.randrange(5)):
  ticket=rng.choice((91,92,93));stored.append({'id':f'shop{i}','kind':rng.choice(('limited','offer')),'enabled':rng.choice((True,False)),'start':now//1000-100,'end':now//1000+100,'rows':[{'id':1500000000+i,'currency':rng.choice(('free','voucher')),'rewards':[{'entityId':ticket,'count':1,'extra':{}}]}]})
 events={}
 for name in ('scorePoint2','scorePoint3'):
  if rng.choice((True,False)):
   cfg={'enabled':rng.choice((True,False))}
   if rng.choice((True,False)):cfg.update(start=now//1000-rng.randrange(200000),end=now//1000+rng.randrange(200000),repeat=rng.choice(('none','daily','weekly')),until=rng.choice((0,now//1000+1,now//1000-1)))
   events[name]=cfg
 cases.append({'stored':stored,'events':events,'now':now})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 events=c['events']
 def configured(_store,name):return events.get(name,{})
 def is_open(store,name,now=None):
  cfg=configured(store,name);return cfg.get('enabled',True) and ('start' not in cfg or liveops.window(cfg,now)['active'])
 with patch.object(offer_shops,'config',lambda _store:{'shops':copy.deepcopy(c['stored'])}),patch.object(liveops,'configured',configured),patch.object(liveops,'is_open',is_open),patch.object(liveops.time,'time',lambda:c['now']/1000):want=offer_shops.active_shops(None,c['now']/1000)
 assert json.loads(line)=={'shops':want},(c,json.loads(line),want)
print('Matched',len(cases),'recruitment-linked offer shop cases')
