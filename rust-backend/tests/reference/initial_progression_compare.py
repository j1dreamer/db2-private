"""Compare initial role progression; Python reference is test-only."""
import copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server.profile import table,character
from server.progression import learn_skills,recalculate
roles=table('role');cases=[]
for row in roles:
 for star in (1,3,5,10,20):
  cases.append({'kind':row['kindId'],'idx':1,'star':star,'player':{'team':{'roles':{},'friendshipAttr':{'hp':200,'atk':5,'def':10,'mdef':4},'titleAttr':{'hp':25,'critRate':0.05}},'guildSkill':{'attr':{'hp':10,'atk':3}}}})
p=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=p.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),p.stderr)
for case,line in zip(cases,lines):
 player=copy.deepcopy(case['player']);role=character(case['kind'],1,case['star']);player['team']['roles']['1']=role;learn_skills(role);recalculate(player,role)
 got=json.loads(line);want={'role':role}
 if got!=want:
  if 'role' in got:print('DIFF',case['kind'],case['star'],[(k,want['role'][k],got['role'].get(k)) for k in want['role'] if want['role'][k]!=got['role'].get(k)])
  raise AssertionError((case,got))
print('Matched',len(cases),'new role progression cases')
