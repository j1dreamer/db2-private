"""Compare recovered battle math against Rust, including immunity and borders."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(1201);cases=[]
for i in range(1000):
 cases.append({'mode':'rebound','attacker':{'missReboundRate':r.choice([0,.2,1]),'invincible':r.choice([True,False,0,1])},'defender':{'reboundDmgRate':r.choice([0,.2,.5,1,1.5]),'reboundDmgHp':r.choice([0,1,30,100,999]),'invincible':r.choice([True,False,0,1])},'damage':r.choice([0,.5,1,2,35,100]),'source':r.choice([0,1,100]),'ignore':r.choice([True,False]),'random':r.choice([0,.1,.5,1]),'battle':r.choice(['TAIL','BOSS','GUILD_BOSS','SMAP','ARENA_PK','PRACTICE'])})
for i in range(500):
 cases.append({'mode':'range','a':{'x':r.randrange(-10,11),'y':r.randrange(-10,11)},'b':{'x':r.randrange(-10,11),'y':r.randrange(-10,11)},'radius':r.randrange(0,12)})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_formula_reference.cjs'),str(root/'server/battle_modules/battle.formula.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for case,x,y in zip(cases,a,b):
 j=json.loads(x);q=json.loads(y)
 for key in j:
  if isinstance(j[key],float):assert math.isclose(j[key],q[key],rel_tol=1e-12,abs_tol=1e-12),(case,j,q)
  else:assert j[key]==q[key],(case,j,q)
print('Matched',len(cases),'rebound and range formulas')
