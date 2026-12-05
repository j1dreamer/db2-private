"""Hero stars and break costs compared with isolated reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import progression,team_actions,inventory
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(302);souls={r['classId']:r['kindId'] for r in table('soul')};rows=[r for r in table('role') if r['classId'] in souls];cases=[]
for _ in range(600):
 row=rng.choice(rows);star=rng.randint(1,20);role=character(row['kindId'],1,star);role['level']=rng.randint(1,150);role['awakeLevel']=rng.randint(0,10);soul=souls[row['classId']]
 p={'coin':100000000,'gem':100000,'costGem':0,'power':0,'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':soul,'count':1000}}},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 cases.append({'player':p,'action':rng.choice(['upgradeRoleStar','roleBreak']),'args':{'teamIndex':'1','bagIndexs':[1]},'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);role=p['team']['roles']['1'];pre=copy.deepcopy(role);got=json.loads(line)
 try:
  team_actions.basis(p,role);team_actions.star(p,role,c['action'],c['args']);progression.learn_skills(role);progression.friendships(p);want={'player':p,'result':{'preRole':pre}};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'hero star/breakthrough and guard cases')
