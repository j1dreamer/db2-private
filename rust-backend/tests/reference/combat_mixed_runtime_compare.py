"""Compare status/periodic MP interleaving with one original scheduler."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(774);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1000):
 def role(id,team):return {'entityId':id,'teamId':team,'died':False,'type':'role','mp':r.choice([0,30,80]),'maxMp':100,'mpPct':0,'addMpRecoverRate':0,'keepMp':0,'mpSkillId':r.choice([0,123]),'fightSkills':{'123':{'data':{'autoClearControl':r.choice([True,False])}}},'curSkillId':0,'isManual':True,'isSummon':False,'unReduceMp':False,'unRecoverMp':False}
 status={'type':1,'kindId':1,'effect':'unRecoverMp','isAttacker':0,'timeout':r.choice([.5,1,2,4]),'overlapTimes':1,'extra':{'status':'unRecoverMp'}};periodic={'type':3,'dynamicType':r.choice([4,5]),'kindId':2,'effect':'mpBuff','skillData':{},'skillLevel':1,'timeout':r.choice([0,1,2,4]),'overlapTimes':1,'extra':{'mp':r.choice([-5,5,20]),'growth':0,'times':r.randint(1,4),'delay':r.choice([0,.5,1])}};periodics=[dict(periodic,kindId=j+2,timeout=r.choice([0,1,2,4]),overlapTimes=r.randint(0,2),extra=dict(periodic['extra'],mp=r.choice([-5,5,20]),delay=r.choice([0,.5,1]))) for j in range(r.randint(1,4))];control={'type':1,'kindId':91,'effect':'dizziness','isAttacker':0,'timeout':r.choice([0,1,2,4]),'overlapTimes':1,'extra':{'status':'dizziness'}};ops=[status,control]+periodics;r.shuffle(ops)
 cases.append({'entities':[role(1,1),role(2,2),role(3,1)],'auto':r.choice([True,False]),'ops':ops,'split':r.randint(0,6),'after':dict(periodic,kindId=99,overlapTimes=r.randint(0,2)),'dt':[r.choice([.1,.25,.5,1]) for _ in range(r.randint(1,15))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_mixed_runtime_reference.cjs'),str(root/'server/battle_modules/battle.buff.js'),str(root/'server/battle_modules/battle.character.js'),str(root/'server/battle_modules/battle.scheduler.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'mixed status and periodic MP scenarios')
