"""Compare training, reset and skills with reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,progression,team_actions
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(111);souls={r['classId']:r['kindId'] for r in table('soul')};rows=[r for r in table('role') if r['classId'] in souls];cases=[]
for _ in range(500):
 row=rng.choice(rows);role=character(row['kindId'],1,20);role['level']=rng.randint(50,120);role['awakeLevel']=rng.choice([0,9,10,15]);progression.learn_skills(role);role['trainUnlockMap']={'1':rng.choice([True,False])};role['trainLevelMap']={'1':rng.randint(0,3)}
 p={'coin':100000000,'gem':100000,'costGem':0,'skillPoint':rng.randint(0,10),'power':0,'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':3,'items':{'1':{'idx':1,'kindId':souls[row['classId']],'count':1000},'2':{'idx':2,'kindId':86,'count':1000},'3':{'idx':3,'kindId':87,'count':1000}}},'friendshipUnlockMap':{},'guildSkill':{'attr':{}},'privateRoleInvestments':{'1':[{'kindId':87,'count':100,'group':'train_1'},{'kindId':102,'count':600,'group':'train_1'}]}}
 action=rng.choice(['upgradeRoleSkill','upgradeRoleAwakeSkill','unlockRoleTrain','trainRole','resetRoleTrain']);args={'teamIndex':1,'type':rng.choice([1,'1']),'isMax':rng.choice([True,False])}
 if action=='upgradeRoleSkill':args['skillKindId']=int(next(iter(role['skills'])))
 if action=='upgradeRoleAwakeSkill':args['skillKindId']=int(next(iter(role['awakeSkills']), '999999'))
 cases.append({'player':p,'args':args,'action':action,'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);role=p['team']['roles']['1'];got=json.loads(line)
 try:
  team_actions.basis(p,role)
  if c['action'] in ('upgradeRoleSkill','upgradeRoleAwakeSkill'):team_actions.skill(p,role,c['action'],c['args']);out={}
  else:out=team_actions.train(p,role,c['action'],c['args'])
  progression.learn_skills(role);progression.friendships(p);want={'player':p,'result':out};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'training/skill actions and guards')
