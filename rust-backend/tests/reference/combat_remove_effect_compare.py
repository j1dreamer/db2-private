"""Compare effect removal query ordering against actual game code."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(794);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(2000):
 extra={'buffIds':[r.randint(1,8) for _ in range(r.randint(0,6))],'effectType':r.choice([None,0,1,2,3])};cases.append({'data':{'effect':'removeBuff','skillData':{},'skillLevel':1,'extra':extra}})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_remove_effect_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'effect removal sequences')
