"""Compare adventure sweeps against the existing server with fixed randomness."""
import contextlib,copy,datetime,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,gameplay,inventory
class Store:
 def __init__(self,p):self.p=copy.deepcopy(p)
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):pass
now=int(time.time()*1000);local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));day=local.date().isoformat();y,w,_=local.isocalendar()
big,small=adventure.maps();allstars={}
for m in small.values():
 b=big[m['bmapId']];allstars.setdefault(str(b['type']),{}).setdefault(str(b['kindId']),{})[str(m['kindId'])]=3
base={'id':1,'level':100,'experience':0,'nextLevelExp':1,'privateDay':day,'privateTaskWeek':f'{y}-{w}','actionPoint':10000,'skillPoint':10,'timesMaxMap':{'actionPoint':160,'skillPoint':10},'nextRecoverTimeMap':{'actionPoint':0,'skillPoint':0},'vip':{'level':16,'buyMapType5Times':0},'gem':1000,'coin':0,'costGem':0,'smapStarMap':allstars,'smapTimesMap':{},'bag':{'lastIdx':0,'items':{}},'team':{'roles':{}}}
rng=random.Random(301);selected=rng.sample([s for s in small.values() if big[s['bmapId']]['type'] in (1,2) and s['repeatable']],12);cases=[]
for m in selected:
 for count in (1,3,11):
  for mode in ('normal','low_ap','low_gem','no_star'):
   p=copy.deepcopy(base);b=big[m['bmapId']]
   if mode=='low_ap':p['actionPoint']=0
   if mode=='low_gem':p['gem']=0
   if mode=='no_star':p['smapStarMap'][str(b['type'])][str(b['kindId'])][str(m['kindId'])]=2
   cases.append({'player':p,'args':{'times':count,'smapId':m['kindId']},'now':now,'draw':1})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 draw=c['draw'];gameplay.secrets.randbelow=lambda n:draw%n;adventure.secrets.choice=lambda a:a[draw%len(a)];inventory.time.time=lambda:now/1000;st=Store(c['player']);got=json.loads(line)
 try:
  result=adventure.skip(st,1,c['args']);want={'player':st.p,'result':{k:v for k,v in result['_temp'].items() if k!='route'}}
 except ValueError:want={'error':True,'player':c['player']}
 if got!=want:raise AssertionError((c['args'],got,want))
print('Matched',len(cases),'adventure sweep cases')
