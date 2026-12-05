"""Compare offer panels and purchase entries against the Python generator."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import inventory,offer_shops
now=1_800_000_000_000;inventory.time.time=lambda:now/1000;day=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7))).date().isoformat();rng=random.Random(617);cases=[]
for _ in range(200):
 kind=rng.choice(('limited','offer','newHero'));shop={'id':'sample','name':'Shop thử','kind':kind,'enabled':rng.choice((True,False)),'start':now//1000-1000,'end':now//1000+10000,'repeat':'none','until':0,'cycleHours':rng.choice((0,24)),'limitPeriod':rng.choice(('daily','event')),'heroes':[100101,100201],'leftResId':4,'itemResId':2,'rows':[]}
 for i in range(3):
  currency=rng.choice(('free','gem','voucher'));shop['rows'].append({'id':1500000000+i,'enabled':rng.choice((True,False)),'currency':currency,'price':0 if currency=='free' else 100,'limit':2,'rewards':[{'entityId':121,'count':2,'extra':{}}],'rotationRewards':[]})
 p={'privateDay':day,'privateCommerce':{'offerCounts':{'sample':{}}},'activity':{'map':{'other':{}}},'extra':{'goodsList':{}}};cases.append({'player':p,'shops':[shop],'now':now})
proc=subprocess.run([sys.argv[2],str(Path(sys.argv[1]).resolve()/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player'])
 with patch.object(offer_shops,'active_shops',lambda *_:copy.deepcopy(c['shops'])):
  p['extra']['goodsList']=offer_shops.catalog(None,p);offer_shops.refresh(None,p)
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'event offer panel cases')
