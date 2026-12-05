"""Bulk five-star preview and execution against reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import team_actions,inventory
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(333);souls={r['classId']:r['kindId'] for r in table('soul')};unique={}
for row in table('role'):
 if row['classId'] in souls:unique.setdefault(row['classId'],row)
rows=list(unique.values());cases=[]
for _ in range(120):
 chosen=rng.sample(rows,rng.randint(1,8));roles={};items={}
 for i,row in enumerate(chosen,1):
  roles[str(i)]=character(row['kindId'],i,rng.randint(1,6));items[str(i)]={'idx':i,'kindId':souls[row['classId']],'count':rng.randint(0,180)}
 p={'coin':rng.randint(0,5000000),'gem':rng.randint(0,3000),'costGem':0,'power':0,'team':{'roles':roles,'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':len(items),'items':items},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 for preview in (True,False):cases.append({'player':copy.deepcopy(p),'preview':preview,'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);run=copy.deepcopy(p) if c['preview'] else p;result=team_actions.upgrade_all_to_five(run);got=json.loads(line);want={'player':p,'result':result}
 if got!=want:raise AssertionError((c,got,want))
print('Matched',len(cases),'bulk five-star preview/execution cases')
