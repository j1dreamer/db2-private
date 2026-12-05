"""Compare random item models with deterministic endpoint draws; Python is test-only."""
import copy, json, subprocess, sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory
now=1760000000000
cases=[]
for kind,row in inventory.entities().items():
    if row['type'] not in ('capsule','starSign'):continue
    for draw in (0,1,7,11,12,29,30,49,50,59,60,79,80,87,88,98,99):
        cases.append({'player':{'bag':{'lastIdx':0,'items':{}},'shop':{}},'kind':kind,'count':3,'extra':{},'now':now,'drawIndex':draw})
inventory.time.time=lambda:now/1000
result=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(x)+'\n' for x in cases),text=True,capture_output=True,check=True)
outputs=result.stdout.splitlines();assert len(outputs)==len(cases),(len(outputs),len(cases),result.stderr)
for case,line in zip(cases,outputs):
    inventory.secrets.randbelow=lambda n:min(case['drawIndex'],n-1)
    p=copy.deepcopy(case['player']);inventory.insert(p,case['kind'],case['count'],case['extra'])
    got=json.loads(line)
    if got!={'ok':p}:raise AssertionError((case,p,got))
print('Matched',len(cases),'random-item insertion cases')
