"""Compare selected special effects with the original game engine."""
import json, random, subprocess, sys
from pathlib import Path
r=random.Random(229); cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 effect=r.choice(['drag','blink','useSkill','unDizziness','unSilence','unConfused','swap','unlockSkills','keepHpRateDmg','hpExchange'])
 t={'x':r.randint(-100,1100),'y':r.randint(0,500),'hp':r.randint(1,1000),'maxHp':1000,'walkSpeed':r.randint(1,10),'unDizzinessRate':r.randint(0,3),'unSilenceRate':r.randint(0,3),'unConfusedRate':r.randint(0,3)};a={'entityId':1234,'hp':r.randint(1,1000),'x':r.randint(-100,1100),'y':r.randint(0,500)}
 e={'hpRate':r.choice([0,.25,.5,1]),'growth':0,'offsetX':r.randint(-500,500),'walkSpeed':r.randint(1,10),'isTargetOffset':r.choice([True,False,0,1]),'isTargetBlink':r.choice([True,False,0,1]),'skillId':123,'skillIds':r.sample(range(100,110),r.randint(1,4)),'backTime':r.choice([0,1,2.5])}
 cases.append({'target':t,'attacker':a,'remove':r.choice([True,False]),'data':{'effect':effect,'extra':e,'skillLevel':1,'skillData':{'kindId':456}}})
text=''.join(json.dumps(c)+'\n' for c in cases)
j=subprocess.run(['node',str(here/'combat_special_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True)
a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'special buff scenarios')
