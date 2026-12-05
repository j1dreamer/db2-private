"""Hero experience and equipment comparisons; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import team_actions,inventory,progression
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(888);roles=table('role');exp={r['level']:r['roleExp'] for r in table('experience')};cases=[]
for _ in range(500):
 row=rng.choice(roles);role=character(row['kindId'],1,rng.randint(1,20));role['level']=rng.randint(1,100);role['awakeLevel']=rng.randint(0,10);role['experience']=rng.randint(0,max(0,exp[role['level']]-1));role['nextLevelExp']=exp[role['level']]
 items={'1':{'idx':1,'kindId':20001,'count':1000},'2':{'idx':2,'kindId':20002,'count':1000}}
 for equip in role['equipments'].values():
  equip['level']=rng.randint(1,role['level']);info=inventory.entity(equip['kindId']);nextid=info.get('evolutionItemId')
  if nextid:
   nextrow=inventory.entity(nextid)
   for kind in nextrow.get('requiredIds') or []:
    if not any(v['kindId']==kind for v in items.values()):i=len(items)+1;items[str(i)]={'idx':i,'kindId':kind,'count':10000}
 p={'level':rng.randint(1,100),'coin':100000000,'gem':0,'costGem':0,'power':0,'vip':{'level':16},'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':len(items),'items':items},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 action=rng.choice(['useExpItem','useExpItemMax','upgradeEquipment','upgradeEquipmentMax','upgradeAllEquipmentMax','evolveEquipment','evolveAllEquipment']);args={'teamIndex':1,'bagIndex':1,'itemCount':rng.randint(1,10),'equipmentType':'evlItem_'+str(rng.randint(1,6))};cases.append({'player':p,'args':args,'action':action,'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);role=p['team']['roles']['1'];got=json.loads(line)
 try:
  team_actions.basis(p,role)
  if c['action'].startswith('useExpItem'):team_actions.use_exp(p,role,c['args'],c['action'].endswith('Max'));out={}
  else:out=team_actions.equipment(p,role,c['action'],c['args'])
  progression.learn_skills(role);progression.friendships(p);want={'player':p,'result':out};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'hero exp/equipment actions and guards')
