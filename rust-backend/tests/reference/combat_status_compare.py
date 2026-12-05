"""Compare overlapping status effects, callbacks and expiration semantics."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(553);cases=[]
for i in range(1000):
 c={'teamId':r.choice([1,2]),'x':r.randrange(0,100),'y':r.randrange(0,100),'walkSpeed':r.choice([100,200]),'curSkillId':r.choice([0,100,101]),'initSkillId':100,'curSkillUninterrupt':r.choice([True,False]),'isManual':True}
 for k in ('confused','silence','repeled','repeled_1','terror','stun'):c[k]=False
 ops=[];count=0
 for j in range(14):
  typ=r.choice(['apply','apply','clear','expire']);op={'type':typ}
  if typ=='apply':
   count+=1;st=r.choice(['confused','silence','repeled','repeled_1','terror','stun']);op['data']={'kindId':count,'effect':st,'type':1,'skillLevel':1,'skillData':{},'timeout':r.choice([0,1,2]),'overlapTimes':r.randrange(0,3),'extra':{'status':st,'walkSpeed':r.choice([0,100])}}
  else:op['id']=r.randrange(1,max(2,count+2))
  ops.append(op)
 cases.append({'character':c,'ops':ops})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_status_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'status effect lifecycle scenarios')
