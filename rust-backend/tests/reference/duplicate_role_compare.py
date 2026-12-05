"""Owned hero rewards compared with the reference server; Python is test-only."""
import copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,adventure
from server.profile import table
souls={r['classId'] for r in table('soul')};roles=[r for r in table('role') if r['classId'] in souls];now=1760000000000
cases=[]
for row in roles:
 for star in (1,3,5,10,20):
  cases.append({'player':{'bag':{'lastIdx':0,'items':{}},'team':{'roles':{'1':{'kindId':row['kindId']}}},'shop':{}},'rewards':[{'entityId':row['kindId'],'count':1,'extra':{'star':star}}],'now':now})
inventory.time.time=lambda:now/1000
p=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=p.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),p.stderr)
for case,line in zip(cases,lines):
 player=copy.deepcopy(case['player']);result=adventure.grant(player,case['rewards']);got=json.loads(line);want={'player':player,'result':result}
 if got!=want:raise AssertionError((case,want,got))
print('Matched',len(cases),'owned hero conversion cases')
