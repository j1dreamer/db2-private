"""Compare the exchange2 UI and saved counters with current commerce rules."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import commerce,economy,liveops
rng=random.Random(794);zone=datetime.timezone(datetime.timedelta(hours=7));cases=[]
for _ in range(100):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);local=datetime.datetime.fromtimestamp(now/1000,zone);day=local.date().isoformat();p={'privateDay':day,'privateCommerce':{'day':day if rng.choice((True,False)) else '2000-01-01','counts':{'exchange2:1':1}},'activity':{'map':{}}};edits={}
 for name in ('exchange2','privateTicketExchange','privateResourceExchange'):
  if rng.choice((True,False)):
   cfg={'enabled':rng.choice((True,False)),'limitPeriod':rng.choice(('daily','weekly','event'))}
   if rng.choice((True,False)):cfg.update(start=now//1000-100,end=now//1000+100,repeat='none')
   edits[name]=cfg
 cases.append({'player':p,'edits':edits,'now':now})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);now=c['now'];local=datetime.datetime.fromtimestamp(now/1000,zone);start=local.replace(hour=0,minute=0,second=0,microsecond=0);end=start+datetime.timedelta(days=1);weekly=start-datetime.timedelta(days=start.weekday());private=p['privateCommerce']
 if private.get('day')!=p['privateDay']:private.update(day=p['privateDay'],counts={})
 def record(_store,key,default=None):return c['edits'] if key=='economy:exchanges' else (default if default is not None else {})
 with patch.object(liveops,'record',record),patch.object(liveops.time,'time',lambda:now/1000):
  configs=economy.exchanges(None)
  for name in ('exchange2','privateTicketExchange','privateResourceExchange'):
   cfg=configs[name];value=copy.deepcopy(cfg);value.update(start_time=int(start.timestamp()*1000),end_time=int(end.timestamp()*1000))
   if cfg.get('limitPeriod')=='weekly' and 'start' not in cfg:value.update(start_time=int(weekly.timestamp()*1000),end_time=int((weekly+datetime.timedelta(days=7)).timestamp()*1000))
   if 'start'in cfg:
    window=liveops.window(cfg);value.update(start_time=window['start']*1000,end_time=window['end']*1000)
   active=economy.active(cfg)
   if not active:value.update(start_time=0,end_time=1)
   value.setdefault('name',name);value.setdefault('desc','Vật phẩm đổi trong server riêng');value.setdefault('resId',126);value.setdefault('priority',300)
   for row in value['list']:
    counts,key=commerce.exchange_counts(p,name,cfg,row['id']);row['buyTimes']=counts.get(key,0)
   if name=='exchange2':p['activity']['exchange2']=value
   elif active:
    target=p['activity']['exchange2'];target['list'].extend(value['list']);target['start_time']=value['start_time'];target['end_time']=value['end_time']
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'exchange display and counter cases')
