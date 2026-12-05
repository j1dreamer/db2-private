"""Compare deterministic Xà Đạo sweeps and failure atomicity."""
import asyncio,contextlib,copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import endless,adventure,gameplay,inventory
class Store:
 def __init__(self,p):self.p=copy.deepcopy(p)
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*args):pass
base={'id':1,'level':100,'coin':0,'gem':0,'costGem':0,'vip':{'level':16,'endlessSkipTimes':0},'bag':{'lastIdx':0,'items':{}},'team':{'roles':{}},'endless':{'topPassId':0}}
cases=[]
for top in (0,1,2,10,50):
 for level in (19,20,100):
  for vip in (0,16):
   for used in (0,1,99):
    p=copy.deepcopy(base);p['endless']['topPassId']=top;p['level']=level;p['vip']={'level':vip,'endlessSkipTimes':used}
    for draw in (0,3):cases.append({'player':p,'now':1700000000000,'draw':draw})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for case,line in zip(cases,lines):
 draw=case['draw'];gameplay.secrets.randbelow=lambda n:draw%n;adventure.secrets.choice=lambda a:a[draw%len(a)];inventory.time.time=lambda:case['now']/1000
 st=Store(case['player']);got=json.loads(line)
 try:
  result=asyncio.run(endless.handle(st,1,'logic.endlessHandler.skip',{}));want={'player':st.p,'result':result['_temp']['entityCountMap']}
 except ValueError:want={'error':True,'player':case['player']}
 if got!=want:raise AssertionError((case,got,want))
print('Matched',len(cases),'endless sweep cases')
