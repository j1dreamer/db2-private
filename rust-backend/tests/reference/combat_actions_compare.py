"""Compare action queue, replacement and cancellation with the original client."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(345);cases=[]
for i in range(1400):
 ops=[];serial=0
 for step in range(25):
  typ=r.choice(['add','add','add','abort','abortAll','update']);op={'type':typ}
  if typ=='add':
   serial+=1;op['action']={'serial':serial,'type':r.choice(['move','hit','skill']),'id':r.randrange(1,5),'singleton':r.choice([True,False]),'isUnStop':r.choice([True,False]),'finished':False,'aborted':False,'updates':0,'finishAt':r.randrange(1,5)}
  elif typ=='abort':op.update(kind=r.choice(['move','hit','skill']),id=r.randrange(1,5),force=r.choice([True,False]))
  elif typ=='abortAll':op['id']=r.randrange(1,5)
  else:op['dt']=r.choice([0,.1,.5,1])
  ops.append(op)
 cases.append({'limit':r.randrange(1,6),'ops':ops})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_actions_reference.cjs'),str(root/'server/battle_modules')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'battle action queue scenarios')
