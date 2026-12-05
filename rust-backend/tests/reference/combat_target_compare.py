"""Compare area selection, ordering, exclusion, distance and random targeting."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(451);cases=[]
for i in range(1500):
 entities={}
 for n in r.sample(range(1,20),r.randrange(0,10)):
  key=r.choice([str(n),f'key{n}',f'0{n}']);entities[key]={'entityId':n,'teamId':r.choice([1,2]),'x':r.randrange(-3,4),'y':r.randrange(-3,4),'hp':r.randrange(0,4),'invincible':r.choice([True,False]),'isShip':r.choice([True,False]),'isSummon':r.choice([True,False])}
 options={'teamId':r.choice([1,2]),'pos':{'x':r.randrange(-3,4),'y':r.randrange(-3,4)},'range':r.randrange(0,6),'isLine':r.choice([True,False]),'direction':r.choice(['left','right']),'skipAttr':r.choice(['','isSummon','invincible']),'targetCount':r.randrange(0,6)}
 cases.append({'entities':entities,'options':options,'filter':r.choice([{}, {'teamId':1},{'isShip':False}]),'mode':r.choice(['min','max']),'allow':r.choice([True,False]),'skip':{str(n):True for n in r.sample(range(1,20),3)},'index':r.randrange(0,10)})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_target_reference.cjs'),str(root/'server/battle_modules/battle.area.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'battle target selection scenarios')
