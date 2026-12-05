"""Compare multi-segment movement, overshoot and zero-length segments."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(209);cases=[]
for i in range(1800):
 path=[{'x':r.randrange(-100,101),'y':r.randrange(-100,101)} for _ in range(r.randrange(2,7))]
 if i%4==0:path[1]=path[0].copy()
 cases.append({'path':path,'speed':r.choice([0,1,10,100,500]),'steps':[r.choice([0,.05,.1,.5,1,10]) for _ in range(8)]})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_move_reference.cjs'),str(root/'server/battle_modules/battle.move.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y);assert len(j)==len(q),(cases[i],j,q)
 for u,v in zip(j,q):
  for k in ('x','y'):assert math.isclose(u[k],v[k],rel_tol=1e-12,abs_tol=1e-12),(cases[i],u,v)
  for k in ('index','finished','stop'):assert u[k]==v[k],(cases[i],u,v)
print('Matched',len(cases),'battle movement scenarios')
