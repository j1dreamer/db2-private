"""Compare mixed buff timing with the original game scheduler and callbacks."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(870);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(800):
 defs=[]
 for j in range(r.randint(0,7)):
  status=r.choice([True,False]);effect=r.choice(['dizziness','invincible']) if status else r.choice(['atkBuff','defBuff','hpBuff','maxHpBuff']);extra={'status':effect} if status else {'symbol':r.choice(['+','*']),'growth':0,{'atkBuff':'atk','defBuff':'def','hpBuff':'hp','maxHpBuff':'maxHp'}[effect]:r.choice([.5,1,2])};defs.append({'type':1 if status else 2,'kindId':j+1,'effect':effect,'isAttacker':r.choice([0,1]),'hitRate':r.choice([0,.3,.8]),'timeout':r.choice([0,1,2]),'overlapTimes':r.randint(0,2),'extra':extra})
 cases.append({'entities':[{'entityId':1,'atk':100,'def':100,'hp':500,'maxHp':1000,'hpPct':50,'died':False},{'entityId':2,'atk':100,'def':100,'hp':500,'maxHp':1000,'hpPct':50,'died':False}],'defs':defs,'rolls':[r.random() for _ in range(10)],'dt':[r.choice([.1,.25,.5,1]) for _ in range(r.randint(0,8))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_buff_runtime_reference.cjs'),str(root/'server/battle_modules/battle.buff.js'),str(root/'server/battle_modules/battle.scheduler.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(float,int)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'mixed buff scheduler scenarios')
