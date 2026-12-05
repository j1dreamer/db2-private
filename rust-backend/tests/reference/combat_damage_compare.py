"""Compare supported ordinary damage with original game character callback."""
import json, math, random, subprocess, sys
from pathlib import Path
r=random.Random(1410);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 c={'died':r.choice([False,False,True]),'hp':r.choice([0,5,20,100]),'maxHp':100,'hpPct':100,'shakeHitTimes':r.randint(0,3),'curSkillId':0,'curLevelHp':0,'buffs':{},'reduceHpTriggerMap':{'a':True,'b':True} if i%2 else {},'mp':r.choice([0,50,100]),'maxMp':100,'mpPct':0,'addMpRecoverRate':0,'unRecoverMp':r.choice([True,False]),'type':'role','mpSkillId':0,'isSummon':False,'teamId':1,'data':{'classId':1}}
 cases.append({'character':c,'amount':r.choice([0,1,5,10]),'show':r.choice([True,False]),'word':r.choice([True,False]),'auto':r.choice([True,False]),'skill':{'kindId':123,'isNoIncHitMp':r.choice([True,False,0,1])}})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_damage_reference.cjs'),str(root/'server/battle_modules/battle.character.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'ordinary damage scenarios')
