"""Compare dynamic child skill setup with game callbacks."""
import json,random,subprocess,sys
from pathlib import Path
r=random.Random(5111);cases=[];here=Path(__file__).resolve().parent;root=Path(sys.argv[1])
for i in range(2000):
 parent={'position':{'x':1},'targets':[2,3],'usedTargetIds':r.choice([[],[1,1,2],[3]])};a={'fightSkills':{'10':parent},'passiveBuffIds':[5]};data={'type':3,'dynamicType':r.choice([1,2]),'skillLevel':1,'skillData':{'kindId':10,'isSameTeam':r.choice([True,False]),'targetType':r.choice([1,2])},'extra':{'skillId':20,'targetOnce':r.choice([True,False,0,1])}};skill={'data':{'isSameTeam':r.choice([True,False]),'type':r.choice([1,3])}};result={'buffInfos':{'a':[{'buffId':8},{'buffId':9}],'b':[{'buffId':10}]}} if i%2 else {};cases.append({'attacker':a,'resolved':{'entityId':r.randint(1,4)} if i%11 else None,'data':data,'skill':skill,'result':result})
text=''.join(json.dumps(c)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_dynamic_skill_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2]],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
for i,(x,y) in enumerate(zip(a,b)):
 if json.loads(x)!=json.loads(y):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'dynamic skill scenarios')
