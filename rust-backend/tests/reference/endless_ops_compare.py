"""Compare noncombat endless map operations against the current backend."""
import asyncio,contextlib,copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import endless
from server.profile import character,table
class Store:
 def __init__(self,p):self.p=copy.deepcopy(p)
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*args):pass
base={'id':1,'level':100,'gem':1000,'costGem':0,'endless':{'topPassId':3,'otherTopPassIdMap':{'402':7},'fruitMapBuyTimes':0,'setPursuitTeamTimesMap':{'401':1,'402':2}}}
cases=[]
for level in (20,54,55,69,70,100):
 for gems in (0,49,50,100,499,500,1000):
  for count in range(7):
   p=copy.deepcopy(base);p['level']=level;p['gem']=gems;p['endless']['fruitMapBuyTimes']=count;cases.append({'player':p,'action':'buyFruitMapTimes','args':{},'now':1700000000000})
  for bmap in (400,401,402,403,408,409):
   p=copy.deepcopy(base);p['level']=level;p['gem']=gems;cases.append({'player':p,'action':'resetSetPursuitTeamTimes','args':{'bmapId':bmap},'now':1700000000000})
ship=table('ship')[0]['kindId']
for bmap in (401,402,403):
 for times in (0,4,5):
  for indices in ([1],[1,2],[2,3],[1,1],[],[8]):
   for ships in ([],[7],[8]):
    p=copy.deepcopy(base);p['team']={'roles':{str(i):character(100101,i) for i in (1,2,3)}};p['bag']={'lastIdx':8,'items':{'7':{'kindId':ship},'8':{'kindId':ship}}};p['endless']['setPursuitTeamTimesMap']={'401':times,'402':times,'403':times};p['endless']['pursuitTeamMap']={'402':{'teamIndexs':[2],'shipIndexs':[8]}}
    cases.append({'player':p,'action':'setPursuitTeamIndexs','args':{'bmapId':bmap,'teamIndexs':indices,'shipIndexs':ships},'now':1700000000000})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 st=Store(c['player']);got=json.loads(line)
 try:
  asyncio.run(endless.handle(st,1,'logic.endlessHandler.'+c['action'],c['args']));want={'player':st.p};assert got==want,(c,got,want)
 except ValueError:assert got=={'error':True,'player':c['player']},(c,got)
print('Matched',len(cases),'endless resource action cases')
