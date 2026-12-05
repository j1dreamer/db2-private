"""Compare dynamic timer registration and cancellation with game scheduler."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(539);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1200):
 timers=[{'interval':r.choice([0,.25,.5,1]),'repeat':r.choice([True,False])} for _ in range(r.randint(1,5))];rules={}
 for id in range(1,len(timers)+1):
  rule={}
  if r.randrange(3)==0:rule['cancel']=[r.randint(1,len(timers))]
  if r.randrange(3)==0:rule['spawn']={'interval':r.choice([0,.5,1]),'repeat':False}
  if rule:rules[str(id)]=rule
 cases.append({'timers':timers,'rules':rules,'dt':[r.choice([.1,.25,.5,1]) for _ in range(r.randint(1,8))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_scheduler_reference.cjs'),str(root/'server/battle_modules/battle.scheduler.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'scheduler mutation scenarios')
