"""Compare skill eligibility, casting delays and reset RNG usage."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(782);cases=[]
for i in range(3600):
 mode='judge' if i%2 else 'shake';kind=r.choice([100,101,107003]);shake=r.choice([0,.5,1]);data={'type':r.choice([1,2,3]),'distance':r.choice([10,50,100]),'mp':r.choice([0,50,100]),'coolTime':r.choice([0,2,5]),'initCoolTime':0,'shakeTime':shake,'shakeBuffIds':r.choice([None,[1,2],[]]),'publicCoolDownTime':r.choice([0,1,3]),'resetRate':r.choice([0,.2,1])}
 skill={'kindId':kind,'level':1,'data':data,'coolDownTime':r.choice([0,1]),'isRateReset':r.choice([True,False]),'isMissile':r.choice([True,False]),'isShaking':r.choice([True,False]),'isCallback':r.choice([True,False]),'shakeTime':shake,'shakeDownTime':r.choice([shake,.2,-1])}
 actor={'x':r.randrange(0,100),'y':r.randrange(0,10),'teamId':r.choice([1,2]),'publicCoolDownTime':r.choice([0,1]),'initSkillData':{'distance':30},'mp':r.choice([0,40,100]),'isManual':r.choice([True,False]),'initSkillId':r.choice([100,101]),'curSkillId':r.choice([100,101]),'unInitAttack':r.choice([True,False]),'targetSilence':r.choice([True,False]),'targetUnAllowed':[100],'usedSkillIdMap':r.choice([{}, {'101':True}]),'buffs':{'singBuff':r.choice([None,{'1':True}])},'shakeHitTimes':5}
 context={'nearestEmpty':r.choice([None,{'x':actor['x'],'y':actor['y']},{'x':actor['x'],'y':actor['y']+1}]),'isPVP':r.choice([True,False]),'isAuto':r.choice([True,False]),'manualSkillIds':[101],'manualShipSkillIds':[102],'reviveIds':[107003],'deadNonSummon':r.randrange(0,3)}
 cases.append({'mode':mode,'skill':skill,'actor':actor,'target':r.choice([None,{'x':r.randrange(0,100)}]),'context':context,'random':r.random()})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_skill_reference.cjs'),str(root/'server/battle_modules/battle.fightskill.js')],input=data,text=True,capture_output=True);
if js.returncode:raise RuntimeError(js.stderr)
rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'skill condition and casting scenarios')
