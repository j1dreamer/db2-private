"""Compare removal across status, static and periodic groups with the game."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(382);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(1000):
 def role(id,team):return {'entityId':id,'teamId':team,'died':False,'type':'role','atk':100,'mp':r.choice([0,30,80]),'maxMp':100,'mpPct':0,'addMpRecoverRate':0,'keepMp':0,'mpSkillId':0,'isSummon':False,'unReduceMp':False,'unRecoverMp':False}
 defs=[]
 for j in range(r.randint(1,8)):
  kind=r.choice([1,2,3]);name={1:'unRecoverMp',2:'atkBuff',3:'mpBuff'}[kind];extra={1:{'status':'unRecoverMp'},2:{'symbol':'+','growth':0,'atk':10},3:{'mp':10,'growth':0,'times':2,'delay':0}}[kind];data={'type':kind,'kindId':r.randint(1,4),'effect':name,'effectType':r.randint(1,2),'isAttacker':r.choice([0,1]),'timeout':r.choice([0,1,2,4]),'overlapTimes':r.randint(0,2),'extra':extra};
  if kind==3:data['dynamicType']=r.choice([4,5])
  defs.append(data)
 remove={'effect':'removeBuff','skillData':{},'skillLevel':1,'extra':{'buffIds':[r.randint(1,4) for _ in range(r.randint(0,2))],'effectType':r.choice([0,1,2])}}
 cases.append({'entities':[role(1,1),role(2,2),role(3,1)],'defs':defs,'rolls':[.1]*10,'auto':False,'split':r.randint(0,5),'remove':remove,'dt':[r.choice([.1,.25,.5,1]) for _ in range(r.randint(1,12))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_remove_mixed_reference.cjs'),str(root/'server/battle_modules/battle.buff.js'),str(root/'server/battle_modules/battle.character.js'),str(root/'server/battle_modules/battle.scheduler.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'mixed buff removal scenarios')
