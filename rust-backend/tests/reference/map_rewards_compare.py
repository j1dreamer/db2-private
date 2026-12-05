"""Compare drop plans to current server with deterministic draw values."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,gameplay
from server.profile import table
maps=table('smap');rng=random.Random(915);cases=[]
for row in rng.sample(maps,140)+[x for x in maps if x['bmapId'] in (401,409,415)][:15]:
 for draw in (0,1,2,3):cases.append({'map':row,'draw':draw})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for case,line in zip(cases,lines):
 draw=case['draw'];gameplay.secrets.randbelow=lambda n:draw%n;adventure.secrets.choice=lambda a:a[draw%len(a)]
 want={'rewards':adventure.reward_plan(case['map'])};got=json.loads(line)
 if got!=want:raise AssertionError((case['map']['kindId'],draw,got,want))
print('Matched',len(cases),'map reward plans')
