"""Compare health-trigger callbacks against the recovered game implementation."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(2215);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 effect=r.choice(['hpPctTrigger','reduceHpTrigger']);extra={'buffIds':[101,102]}
 if effect=='hpPctTrigger':extra.update({'lowHpPct':r.choice([None,25,50]),'upHpPct':r.choice([None,75,90]),'isInstant':r.choice([True,False,0,1]),'rate':r.choice([0,.3,1])})
 else:extra['hpPct']=r.choice([0,.1,.5,1])
 cases.append({'data':{'effect':effect,'kindId':1,'skillData':{},'skillLevel':1,'extra':extra},'maxHp':100,'hpPct':r.randint(0,100),'roll':r.random(),'changes':[{'delta':r.choice([-60,-10,0,10]),'hpPct':r.randint(0,100)} for _ in range(r.randint(0,4))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_health_trigger_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'health trigger scenarios')
