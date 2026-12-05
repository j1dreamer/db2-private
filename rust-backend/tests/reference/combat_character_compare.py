"""Compare HP and MP transitions against original client character methods."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(811);cases=[]
for i in range(1800):
 op=r.choice(['recoverHp','recoverMp','reduceMp']);skill=r.choice([0,123]);c={'hp':r.choice([0,30,80,100,110]),'maxHp':100,'hpPct':100,'mp':r.choice([0,30,80,100,110]),'maxMp':100,'mpPct':0,'keepMp':r.choice([0,10]),'recoverHpRate':r.choice([0,.5,1]),'addHpRecoverRate':r.choice([0,.1]),'addRecoverHpRedHitDmgRate':r.choice([0,.2]),'addMpRecoverRate':r.choice([0,.2]),'unRecoverHp':r.choice([True,False,0,1]),'recoverHp2Dmg':r.choice([True,False,0,1]),'unRecoverMp':r.choice([True,False,0,1]),'isSummon':r.choice([True,False,0,1]),'type':r.choice(['role','missile']),'mpSkillId':skill,'teamId':r.choice([1,2]),'fightSkills':{'123':{'data':{'autoClearControl':r.choice([True,False,0,1])}}},'reduceHpTriggerMap':{'x':True,'y':True} if i%2 else {}}
 cases.append({'character':c,'op':op,'amount':r.choice([0,1,25,100]),'show':r.choice([True,False]),'word':r.choice([True,False]),'auto':r.choice([True,False])})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_character_reference.cjs'),str(root/'server/battle_modules/battle.character.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-13,abs_tol=1e-13)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if not same(j,q):raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'HP and MP transition cases')
