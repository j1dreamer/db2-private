"""Compare private exchange execution with the original Python rules."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import commerce,economy,inventory
now=1_800_000_000_000;inventory.time.time=lambda:now/1000;rng=random.Random(602);zone=datetime.timezone(datetime.timedelta(hours=7));day=datetime.datetime.fromtimestamp(now/1000,zone).date().isoformat()
items=[121,124,125,145,151,157,1,2];cases=[]
rows=[(90001,'121x10','119x10'),(90150,'125x1,145x1,151x1','2x1000'),(90151,'157x1','1x1000'),(90152,'1x2500','2x1000'),(90153,'1x1','119x1')]
for _ in range(250):
 ident,need,get=rng.choice(rows);name='privateTicketExchange' if ident<90101 else 'privateResourceExchange';stacks={str(i+1):{'idx':i+1,'kindId':kind,'count':rng.randrange(0,5001)} for i,kind in enumerate(items)};p={'id':1,'privateDay':day,'bag':{'lastIdx':len(stacks),'items':stacks},'privateCommerce':{'day':day,'counts':{}},'shop':{'randomBoxList':{}},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'gem':100,'costGem':0,'vip':{'level':0}}
 period=rng.choice(('daily','weekly','event'));cfg={'enabled':rng.choice((True,True,False)),'start':now//1000-100,'end':now//1000+100,'repeat':'none','limitPeriod':period,'list':[{'id':ident,'needDesc':need,'getDesc':get,'maxBuyTimes':rng.choice((0,1,3))}]}
 if rng.choice((True,False)):
  used=rng.randrange(4);key=f'{name}:{ident}'
  if period=='daily':p['privateCommerce']['counts'][key]=used
  elif period=='weekly':
   monday=(datetime.datetime.fromtimestamp(now/1000,zone).date()-datetime.timedelta(days=datetime.datetime.fromtimestamp(now/1000,zone).weekday())).isoformat();p['privateCommerce']['weeklyCounts']={monday:{key:used}}
  else:p['privateCommerce']['eventCounts']={f"{name}:{cfg['start']}":{str(ident):used}}
 cases.append({'player':p,'name':name,'config':cfg,'id':ident,'now':now})
proc=subprocess.run([sys.argv[2],str(Path(sys.argv[1]).resolve()/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 got=json.loads(line);p=copy.deepcopy(c['player'])
 try:
  with patch.object(economy,'exchanges',lambda _store:{c['name']:c['config']}):result=commerce.exchange(p,'exchange2Buy',{'id':c['id']})
  assert got=={'player':p,'result':result},(c,got,p,result)
 except ValueError:
  assert 'error' in got and got['player']==c['player'],(c,got)
print('Matched',len(cases),'private exchange cases')
