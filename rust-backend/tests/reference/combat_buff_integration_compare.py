"""Compare mixed status/static activation and expiry with original game code."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(262);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1200):
 defs=[]
 for j in range(r.randint(0,8)):
  status=r.choice([True,False]);effect=r.choice(['dizziness','invincible']) if status else r.choice(['attackBuff','defenceBuff']);extra={'status':effect} if status else {'symbol':r.choice(['+','*']),'growth':0,'atk' if effect=='attackBuff' else 'def':r.choice([.5,1,2])}
  defs.append({'type':1 if status else 2,'kindId':j+10,'effect':effect,'isAttacker':r.choice([0,1]),'hitRate':r.choice([0,.3,.8]),'timeout':r.choice([0,1,2]),'overlapTimes':r.randint(0,2),'extra':extra})
 cases.append({'entities':[{'entityId':1,'atk':100,'def':100},{'entityId':2,'atk':100,'def':100}],'defs':defs,'rolls':[r.random() for _ in range(10)],'expire':r.choice([True,False])})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_buff_integration_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'mixed buff integration scenarios')
