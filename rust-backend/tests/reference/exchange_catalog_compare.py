"""Compare exchange defaults and persisted web edits with the Python server."""
import json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import economy,liveops
rng=random.Random(154);cases=[]
for _ in range(200):
 edits={}
 for name in ('exchange2','privateTicketExchange','privateResourceExchange'):
  if rng.choice((True,False)):
   edit={'enabled':rng.choice((True,False)),'limitPeriod':rng.choice(('daily','weekly','event'))}
   if rng.choice((True,False)):
    ids=([90001,90090,90100] if name=='privateTicketExchange' else [90101,90150] if name=='privateResourceExchange' else [1,2]);edit['list']=[{'id':v,'needDesc':'121x2','getDesc':'119x3','maxBuyTimes':5}for v in rng.sample(ids,rng.randrange(len(ids)+1))]
   edits[name]=edit
 cases.append(edits)
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for edits,line in zip(cases,lines):
 with patch.object(liveops,'record',lambda _store,key,default=None:edits if key=='economy:exchanges' else (default if default is not None else {})):
  configs=economy.exchanges(None);want={name:configs[name] for name in ('exchange2','privateTicketExchange','privateResourceExchange')}
 assert json.loads(line)==want,(edits,json.loads(line),want)
print('Matched',len(cases),'exchange catalog cases')
