"""Compare base goods, cards and Dreamland-linked stock with Python."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import commerce,economy,inventory,liveops,offer_shops
rng=random.Random(952);zone=datetime.timezone(datetime.timedelta(hours=7));cases=[]
for _ in range(200):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);day=datetime.datetime.fromtimestamp(now/1000,zone).date().isoformat();edits={}
 for ident in (1,2,3,4,5,6,901,902,903,904):
  if rng.randrange(4)==0:edits[str(ident)]={'cost':rng.randrange(1,500),'point':rng.randrange(1,100),'enabled':rng.choice((True,False)),'allowGem':rng.choice((True,False))}
 dream={'enabled':rng.choice((True,False)),'options':{'linkDiceShop':rng.choice((True,False))}}
 if rng.choice((True,False)):dream.update(start=now//1000-3600,end=now//1000+3600,repeat='daily',until=0)
 p={'privateDay':day,'privateCommerce':{'day':day if rng.choice((True,False)) else '2000-01-01','counts':{'goods:1':1}},'extra':{'goodsList':{}},'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':2,'count':rng.randrange(100)}}}}
 cases.append({'player':p,'edits':edits,'dream':dream,'now':now})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);edits=c['edits'];dream=c['dream'];now=c['now'];store=object()
 def record(_store,key,default=None):return edits if key=='economy:goods' else (dream if key=='activity:dream' else (default if default is not None else {}))
 def configured(_store,name):return dream if name=='dream' else {}
 def is_open(_store,name,now=None):
  cfg=configured(_store,name);return cfg.get('enabled',True) and ('start' not in cfg or liveops.window(cfg,now)['active'])
 with patch.object(liveops,'record',record),patch.object(liveops,'configured',configured),patch.object(liveops,'is_open',is_open),patch.object(offer_shops,'catalog',lambda *_:{}),patch.object(inventory.time,'time',lambda:now/1000):
  private=p['privateCommerce']
  if private.get('day')!=p['privateDay']:private.update(day=p['privateDay'],counts={})
  for field,_,_,_ in commerce.CARDS.values():p.setdefault(field,0)
  p.setdefault('buyGoodsTimesMap',{});offers=economy.goods(store);p['extra']['goodsList']=commerce.catalog(p,store);p['topUpPoint']=sum(item['count'] for item in p['bag']['items'].values() if item['kindId']==2 and inventory.active(item))
 want={'player':p,'offers':{str(k):v for k,v in offers.items()}}
 assert json.loads(line)==want,(c,json.loads(line),want)
print('Matched',len(cases),'base goods and card catalog cases')
