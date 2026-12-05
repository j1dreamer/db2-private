"""Compare attack and movement AI decisions with original behavior nodes."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(270);cases=[]
statuses=['attack','missile','summon','convert','buff','singBuff','shake','shaking','not public cd','not cd','no enough mp','is manual skill','no skill',"can't use init skill",'not in range','not in empty Pos','unknown']
for i in range(2400):
 mode=r.choice(['attack','moveTarget','moveEmpty']);c={'x':r.randrange(-100,101),'y':r.randrange(-100,101),'targetId':r.choice([1,2,None]),'curSkillId':r.choice([100,101,102]),'initSkillId':100,'isManual':True,'unAttack':r.choice([True,False,0,1]),'unMove':r.choice([True,False,0,1]),'tail1Silence':r.choice([True,False,0,1]),'tailAllowed':[100,102],'silence':r.choice([True,False,0,1]),'type':r.choice(['role','mob']),'fightSkillList':[{'kindId':100,'data':{'type':1}},{'kindId':101,'data':{'type':3}},{'kindId':102,'data':{'type':1}}],'isReAttack':r.choice([True,False,0,1]),'drag':r.choice([True,False,0,1]),'repeled':r.choice([True,False,0,1]),'swaped':r.choice([True,False,0,1]),'terror':r.choice([True,False,0,1])}
 board={'curTargetId':r.choice([1,2,None]),'selectSkillIdx':r.randrange(0,5),'distanceLimit':r.randrange(0,60),'toTargetMoved':r.choice([True,False,0,1]),'targetPos':r.choice([None,{'x':r.randrange(-100,101),'y':r.randrange(-100,101)}]),'emptyPos':r.choice([None,{'x':r.randrange(-100,101),'y':r.randrange(-100,101)}]),'tempPosY':r.randrange(-100,101),'toEmptyPosMoved':r.choice([True,False,0,1])}
 target=r.choice([None,{'entityId':1,'x':r.randrange(-100,101),'y':r.randrange(-100,101)},{'entityId':2,'x':r.randrange(-100,101),'y':r.randrange(-100,101)}]);outcome={'status':r.choice(statuses),'distance':r.randrange(0,100),'emptyPos':{'x':10,'y':20}}
 if r.randrange(4)==0:outcome['targetAfter']=r.choice([1,2,None])
 cases.append({'mode':mode,'character':c,'board':board,'target':target,'outcome':outcome,'nearest':r.choice([1,2,None]),'debugSkill':r.choice([-1,-1,0,2])})
data=''.join(json.dumps(c)+'\n' for c in cases);js=subprocess.run(['node',str(here/'combat_ai_reference.cjs'),str(root/'server/battle_modules')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if j!=q:raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'combat AI decision scenarios')
