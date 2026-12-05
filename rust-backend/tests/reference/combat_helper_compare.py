"""Compare helper effects and target requests with game callbacks."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(131);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);cases=[]
for i in range(2000):
 effect=r.choice(['helperMaster','helperTeam']);extra={'maxHpRate':r.choice([0,.05,.2]),'mp':r.choice([0,20,100]),'buffIds':[100,101],'isSameTeam':r.choice([True,False,0,1])}
 if i%2:extra['getTargetsSkillId']=2
 cases.append({'character':{'teamId':1,'targetTeamId':2,'master':{'entityId':3,'maxHp':1000,'died':r.choice([True,False,0,1])}},'data':{'effect':effect,'kindId':1,'skillData':{'kindId':45},'skillLevel':1,'extra':extra},'resolved':[{'entityId':j+5} for j in range(r.randint(0,4))]})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_helper_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'helper effect scenarios')
