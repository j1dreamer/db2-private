"""Compare nested AI behavior tree outcomes and call ordering."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(913);cases=[]
for case in range(1000):
 leaves={};conditions={};counter=[0]
 def create(depth):
  typ=r.choice(['leaf','condition'] if depth==0 else ['leaf','condition','sequence','select','parallel','loop']);counter[0]+=1;id=str(counter[0])
  if typ=='leaf':leaves[id]=[r.randrange(3) for _ in range(5)];return {'type':typ,'id':id}
  if typ=='condition':conditions[id]=[r.choice([True,False]) for _ in range(5)];return {'type':typ,'id':id}
  if typ=='loop':conditions[id]=[r.choice([True,False]) for _ in range(5)];return {'type':typ,'id':id,'child':create(depth-1)}
  return {'type':typ,'policy':r.randrange(2),'children':[create(depth-1) for _ in range(r.randrange(0,4))]}
 tree=create(3);cases.append({'tree':tree,'leaves':leaves,'conditions':conditions,'ticks':8})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_behavior_reference.cjs'),str(root/'server/battle_modules/battle.libBT.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'multi-tick AI behavior tree scenarios')
