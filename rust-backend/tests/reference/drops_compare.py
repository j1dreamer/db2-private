"""Compare Rust reward parsing and drop tables to the reference server; test-only."""
import json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import gameplay,item_actions
classes=sorted({r['classId'] for r in gameplay.rows('drop')})
cases=[{'action':'draw','class':c,'draw':n} for c in classes for n in (0,1,5,20,49,50,99,999,999999)]
cases += [{'action':'random','text':s,'draw':n} for s in ('101x3_R0.5,124x2_W0.25,125x1_W0.75','124x5_R0.000001,125x1_R1','1001_star_3x2_W0.1,101x100_W0.9') for n in (0,1,99999,100000,249999,250000,499999,500000,749999,750000,999999)]
cases += [{'action':'description','text':s} for s in ('101x3,1001_star_3x2',' 121x2, ,124x10 ', '', '101_star_x2', 'abc', '1x1_foo', '12x')]
p=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(x)+'\n' for x in cases),text=True,capture_output=True,check=True)
lines=p.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),p.stderr)
for case,line in zip(cases,lines):
 n=case.get('draw',0);gameplay.secrets.randbelow=lambda upper:min(n,upper-1)
 try:
  result=gameplay.drops(case['class']) if case['action']=='draw' else item_actions.random_description(case['text']) if case['action']=='random' else item_actions.description(case['text'])
  want={'ok':result}
 except (ValueError,IndexError):want={'error':True}
 got=json.loads(line)
 if got!=want:raise AssertionError((case,want,got))
print('Matched',len(cases),'drop and description cases across',len(classes),'classes')
