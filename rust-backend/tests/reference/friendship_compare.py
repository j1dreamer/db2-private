"""Friendship activation and skill unlocking against reference; test-only."""
import copy,json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import progression
from server.profile import table,character
rng=random.Random(555);roles=table('role');byclass={}
for row in roles:byclass.setdefault(row['classId'],row['kindId'])
cases=[]
for row in table('friendship'):
 if any(c not in byclass for c in row['requiredClassIds']):continue
 for complete in (False,True):
  owned={}
  for i,c in enumerate(row['requiredClassIds'],1):
   role=character(byclass[c],i,rng.randint(1,10));role['awakeLevel']=rng.randint(0,10);owned[str(i)]=role
  unlock={str(c):(complete or i>0) for i,c in enumerate(row['requiredClassIds'])}
  p={'team':{'roles':owned,'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'friendshipUnlockMap':{str(row['kindId']):unlock},'guildSkill':{'attr':{}},'power':0};cases.append({'player':p})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);progression.learn_skills(p['team']['roles']['1']);progression.friendships(p);got=json.loads(line);want={'player':p}
 if got!=want:raise AssertionError((c,got,want))
print('Matched',len(cases),'friendship and skill unlock cases')
