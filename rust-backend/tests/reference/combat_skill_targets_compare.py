"""Compare skill targeting, offsets and RNG selection with the game engine."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(404);cases=[]
for i in range(1800):
 entities={}
 for n in range(1,11):entities[str(n)]={'entityId':n,'teamId':1 if n<=5 else 2,'x':r.randrange(-100,101),'y':r.randrange(-100,101),'hpPct':r.randrange(0,101),'mpPct':r.randrange(0,101),'invincible':r.choice([True,False]),'isShip':r.choice([None,None,False,True]),'isSummon':r.choice([True,False]),'confused':r.choice([True,False])}
 entities['1']['isShip']=None;entities['6']['isShip']=None;actor=entities[str(r.randrange(1,11))];target=entities[str(r.randrange(1,11))]
 skill={'isMissile':r.choice([True,False]),'position':r.choice([None,{'x':10,'y':20}]),'data':{'targetType':r.randrange(1,9),'targetCount':r.randrange(1,6),'isSameTeam':r.choice([True,False]),'isNoSelf':r.choice([True,False]),'isTargetOffset':r.choice([True,False]),'isLine':r.choice([True,False]),'range':r.randrange(0,150),'offsetDistance':r.randrange(0,50)}}
 cases.append({'actor':actor,'target':target,'skill':skill,'entities':entities,'draw':r.randrange(0,10)})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_skill_targets_reference.cjs'),str(root/'server/battle_modules')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'multi-target skill scenarios')
