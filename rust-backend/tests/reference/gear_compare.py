"""Hero equip/unequip comparison with isolated reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,progression,team_actions
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(952);rows=table('role');bytype={t:[k for k,v in inventory.entities().items() if v['type']==t] for t in ('stone','artifact','capsule','starSign')};cases=[]
for _ in range(450):
 role=character(rng.choice(rows)['kindId'],1,rng.randint(1,20));role['level']=100;role['awakeLevel']=rng.choice([0,5,10,20]);typ=rng.choice(['Stone','Artifact','Capsule','StarSign']);low=typ[0].lower()+typ[1:];slots=team_actions.slots(role,typ)
 if slots and rng.choice([True,False]):
  old=inventory.model(rng.choice(bytype[low]));role['equipments'][rng.choice(slots)]=old
 items={}
 for i in range(3):item=inventory.model(rng.choice(bytype[low]));item['idx']=i+1;items[str(i+1)]=item
 p={'level':100,'power':0,'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':3,'items':items},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 action=rng.choice(['equip','equipAll','unEquip','unEquipAll'])+typ;args={'teamIndex':1,'bagIndex':1,'equipmentType':rng.choice(slots) if slots else 'invalid'};cases.append({'player':p,'action':action,'args':args,'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);role=p['team']['roles']['1'];got=json.loads(line)
 try:
  team_actions.basis(p,role);team_actions.gear(p,role,c['action'],c['args']);progression.learn_skills(role);progression.friendships(p);want={'player':p};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'equip/unequip actions and guards')
