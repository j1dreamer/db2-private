"""Compare delayed dynamic-effect scheduling with the original battle callbacks."""
import json, math, random, subprocess, sys
from pathlib import Path
r=random.Random(651);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 cases.append({'data':{'timeout':r.randint(0,30),'extra':{'delay':r.randint(0,10),'times':r.randint(1,8)},'dynamicType':r.choice([1,2]),'skillData':{'kindId':123},'skillLevel':1},'attacker':{'entityId':1,'fightSkills':{'123':{'usedTargetIds':[1,2],'other':4}}},'fire':r.choice([True,False]),'ticks':r.randint(0,12),'remove':r.choice([True,False])})
text=''.join(json.dumps(c)+'\n' for c in cases)
j=subprocess.run(['node',str(here/'combat_dynamic_schedule_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True)
a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'dynamic buff scheduling scenarios')
