"""Compare game dodge boundaries and random-number consumption."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(1777);cases=[]
for i in range(2500):
 a={'entityId':1,'level':r.randrange(1,100),'hit':r.choice([0,50,90,100,150]),'hitRate':r.choice([0,.1,.5]),'addHitRate':r.choice([0,.1]),'atkIgnoreDodgeRate':r.choice([0,.1,.3])}
 d={'entityId':2,'level':r.randrange(1,100),'died':False,'dodge':r.choice([0,10,100,1000]),'dodgeRate':r.choice([0,.1,.3]),'extraDodgeRate':r.choice([0,.1])}
 cases.append({'attacker':a,'defender':d,'skill':{'data':{'extraHit':r.choice([0,10,50]),'isMustHit':r.choice([True,False])}},'expectDodge':r.choice([0,1,100,1000]),'random':r.choice([0,.1,.5,.9,1]),'isPVP':r.choice([True,False])})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_dodge_reference.cjs'),str(root/'server/battle_modules/battle.fightskill.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'battle dodge scenarios')
