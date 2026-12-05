"""Inventory sale comparisons against reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,bag_actions
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(11)
rows=list(inventory.entities().items());cases=[]
for k,row in rows:
 p={'coin':999999999999999999999,'bag':{'items':{'1':{'idx':1,'kindId':k,'count':5}}}}
 cases.append({'player':p,'args':{'bagIndexs':['01'],'itemCounts':[rng.randint(1,5)]},'now':now})
for _ in range(200):
 selected=rng.sample(rows,3);p={'coin':0,'bag':{'items':{str(i+1):{'idx':i+1,'kindId':k,'count':5} for i,(k,_) in enumerate(selected)}}};cases.append({'player':p,'args':{'bagIndexs':[1,2,3],'itemCounts':[1,2,3]},'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);gain=0;got=json.loads(line)
 try:
  keys=bag_actions.indices(c['args']['bagIndexs'])
  for key,n in zip(keys,c['args']['itemCounts']):
   item=inventory.bag_item(p,key);row=inventory.entity(item['kindId'])
   if row['type'] in ('money','box') or row['price']<=0:raise ValueError('forbidden')
   gain+=row['price']*n;bag_actions.take_index(p,key,n)
  p['coin']+=gain;want={'player':p,'result':{'101':gain}};assert got==want,(c,want,got)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'sale and rejection cases')
