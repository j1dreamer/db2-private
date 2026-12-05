"""Compare mixed reward batches that grant new heroes; Python reference is test-only."""
import copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server.profile import table
from server.adventure import grant
roles=table('role');cases=[]
for row in roles:
 for star in (1,3,5,10,20):
  p={'coin':100,'power':0,'bag':{'lastIdx':0,'items':{}},'team':{'roles':{},'friendshipAttr':{'hp':200,'atk':5,'def':10,'mdef':4},'titleAttr':{'hp':25,'critRate':0.05}},'guildSkill':{'attr':{'hp':10,'atk':3}}}
  cases.append({'player':p,'rewards':[{'entityId':101,'count':5,'extra':{}},{'entityId':row['kindId'],'count':1,'extra':{'star':star}}],'now':1760000000000})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for case,line in zip(cases,lines):
 p=copy.deepcopy(case['player']);result=grant(p,case['rewards']);want={'player':p,'result':result};got=json.loads(line)
 if got!=want:raise AssertionError((case,want,got))
print('Matched',len(cases),'new hero reward batches')
