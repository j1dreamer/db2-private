"""Reset and evolution differential checks; Python is test-only."""
import contextlib,copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,progression,team_actions
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(73);souls={r['classId']:r['kindId'] for r in table('soul')};rows=[r for r in table('role') if r['classId'] in souls];cases=[]
class Store:
 def __init__(self,p):self.p=copy.deepcopy(p)
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,account):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*args):pass
for n in range(450):
 row=rng.choice(rows);role=character(row['kindId'],1,20);role['level']=100;role['awakeLevel']=rng.randint(0,5);role['evolveSkillRateIncreaseTimes']=rng.randint(0,5);progression.learn_skills(role)
 for skill in role['skills'].values():skill['level']=100
 p={'id':1,'coin':100000000,'gem':100000,'costGem':0,'skillPoint':10,'power':0,'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':2,'items':{'1':{'idx':1,'kindId':souls[row['classId']],'count':1000},'2':{'idx':2,'kindId':85,'count':50}}},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 action=rng.choice(['resetRole','evolveRole','increaseEvolveSkillSuccessRate','evolveRoleSkill']);args={'teamIndex':1,'skillKindId':int(rng.choice(list(role['skills'])))}
 if action=='resetRole':
  p['privateRoleBases']={'1':copy.deepcopy(role)};p['privateRoleInvestments']={'1':[{'kindId':101,'count':100,'group':'progression'},{'kindId':'skillPoint','count':2,'group':'progression'}]};role['equipments']['stoneItem_1']={'kindId':60101,'level':1,'count':1}
 if action=='evolveRole' and n%2==0:
  for item in role['equipments'].values():
   nextid=inventory.entity(item['kindId']).get('evolutionItemId')
   if nextid:item['kindId']=nextid
 cases.append({'player':p,'action':action,'args':args,'now':now,'draw':rng.choice([0,500000,999999])})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 inventory.secrets.randbelow=lambda n:min(c['draw'],n-1);st=Store(c['player']);route='logic.teamHandler.'+c['action'];got=json.loads(line)
 try:
  response=team_actions.handle(st,1,route,c['args']);out={k:v for k,v in response['_temp'].items() if k!='route'};want={'player':st.p,'result':out};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'reset/evolution actions and guards')
