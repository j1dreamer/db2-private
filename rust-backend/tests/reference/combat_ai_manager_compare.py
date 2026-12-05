"""Compare registration, removal and speed-prioritized AI update order."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(3011);cases=[]
for i in range(1200):
 ops=[]
 for step in range(16):
  typ=r.choice(['add','add','remove','speed','update']);op={'type':typ}
  if typ=='add':op['characters']=[{'entityId':r.randrange(1,20),'type':r.choice(['role','mob','missile']),'brainName':'test','atkSpeedRate':r.choice([.5,1,1,2,3]),'hasAction':r.choice([True,True,False])} for _ in range(r.randrange(0,5))]
  if typ=='remove':op['id']=r.randrange(1,20)
  if typ=='speed':op.update(id=r.randrange(1,20),speed=r.choice([.5,1,2,3]))
  ops.append(op)
 ops.append({'type':'update'});cases.append({'ops':ops})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_ai_manager_reference.cjs'),str(root/'server/battle_modules/battle.aiManager.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'AI manager update-order scenarios')
