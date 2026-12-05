"""Compare numeric buff overlap and expiry with original game lifecycle."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(632);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1000):
 c={'atk':100,'def':100,'mdef':100,'maxHp':1000,'hp':500,'hpPct':50};ops=[];count=0
 for j in range(12):
  typ=r.choice(['apply','apply','clear','expire']);op={'type':typ}
  if typ=='apply':
   count+=1;key=r.choice(['atk','def','mdef']);op['data']={'type':2,'kindId':count,'effect':key,'skillData':{},'skillLevel':1,'timeout':r.choice([0,1,2]),'overlapTimes':r.randint(0,2),'extra':{'symbol':r.choice(['+','*']),'growth':0,key:r.choice([.5,1,2])}}
  else:op['id']=r.randint(1,max(1,count+1))
  ops.append(op)
 cases.append({'character':c,'attacker':{'maxHp':1000},'ops':ops})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_static_lifecycle_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(float,int)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'static buff lifecycle scenarios')
