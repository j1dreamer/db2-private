"""Compare delay, repeat and scheduler callback timing against original client."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(821);cases=[]
for i in range(1000):cases.append({'interval':r.choice([0,.1,.2,.5,1]),'repeat':r.choice([None,0,1,2,4294967294]),'delay':r.choice([0,.1,.3,1]),'updates':[r.choice([0,.05,.1,.2,.5,1]) for _ in range(15)]})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'scheduled_timer_reference.cjs'),str(root/'server/battle_modules/battle.scheduler.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for c,x,y in zip(cases,a,b):
 j=json.loads(x);q=json.loads(y)
 for k in ('fired','elapsed'):
  v=j.pop(k);w=q.pop(k)
  if isinstance(v,list):assert len(v)==len(w) and all(math.isclose(a,b,rel_tol=1e-13,abs_tol=1e-13) for a,b in zip(v,w)),(c,v,w)
  else:assert math.isclose(v,w,rel_tol=1e-13,abs_tol=1e-13),(c,v,w)
 if j!=q:raise AssertionError((c,j,q))
print('Matched',len(cases),'scheduled callback scenarios')
