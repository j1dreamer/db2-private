"""Compare buff hit, recipient, and emitted metadata with game traversal."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(290);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 defs=[]
 for j in range(r.randint(0,7)):
  d={'kindId':j+10,'effectId':j+100,'extra':{'hitRate':r.choice([0,.3,.8])},'isAttacker':r.choice([True,False,0,1])}
  if j%2:d['hitRate']=r.choice([0,.1,.9])
  if j%3:d['wordId']=j+200
  defs.append(d)
 cases.append({'target':{'entityId':1},'attacker':{'entityId':2},'definitions':defs,'skill':{'kindId':101},'level':2,'nextId':10,'rolls':[r.random() for _ in range(8)]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_activate_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'buff activation scenarios')
