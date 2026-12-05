"""Compare integrated status activation/removal with the original game callbacks."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(186);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1000):
 defs=[]
 for j in range(r.randint(0,8)):
  effect=r.choice(['dizziness','invincible','unAction']);defs.append({'type':1,'kindId':r.randint(1,5),'effect':effect,'effectType':r.randint(1,2),'isAttacker':r.choice([0,1]),'hitRate':r.choice([0,.3,.8]),'timeout':r.choice([0,1,2]),'overlapTimes':r.randint(0,2),'extra':{'status':effect}})
 cases.append({'entities':[{'entityId':1},{'entityId':2}],'defs':defs,'rolls':[r.random() for _ in range(10)],'remove':{'effect':'removeBuff','extra':{'buffIds':[r.randint(1,5) for _ in range(r.randint(0,3))],'effectType':r.randint(0,2)},'skillData':{},'skillLevel':1}})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_status_integration_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True);
if j.returncode: raise RuntimeError(j.stderr)
p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'integrated status activation and removal scenarios')
