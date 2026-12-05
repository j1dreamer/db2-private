"""Compare periodic energy commands with the original game callback."""
import json, random, subprocess, sys
from pathlib import Path
r=random.Random(108);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 t={'entityId':1,'teamId':1,'unReduceMp':r.choice([True,False,0,1])};team=[{'entityId':j+10,'teamId':1,'died':False} for j in range(r.randint(0,5))]
 cases.append({'target':t,'team':team,'data':{'type':3,'dynamicType':r.choice([4,5]),'skillLevel':r.randint(1,5),'skillData':{},'extra':{'mp':r.choice([-20,0,5,10]),'growth':r.choice([-1,0,1])}}})
text=''.join(json.dumps(c)+'\n' for c in cases)
j=subprocess.run(['node',str(here/'combat_dynamic_energy_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True)
a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'dynamic energy scenarios')
