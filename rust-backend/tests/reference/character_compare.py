import sys,json,subprocess
from pathlib import Path
root = Path(sys.argv[1]).resolve()
probe = sys.argv[2]
sys.path.insert(0, str(root))
from server.profile import table,character
roles=table('role')
inputs=[{'kind':r['kindId'],'idx':123,'star':s} for r in roles for s in range(1,11)]
p=subprocess.run([probe, str(root / 'tables')],input=''.join(json.dumps(x)+'\n' for x in inputs),text=True,capture_output=True,check=True)
outputs=p.stdout.splitlines()
assert len(outputs)==len(inputs),(len(outputs),len(inputs),p.stderr)
for x,line in zip(inputs,outputs):
    got=json.loads(line);want=character(x['kind'],x['idx'],x['star'])
    if got!=want:
        print('MISMATCH',x,[(k,want[k],got[k]) for k in want if want[k]!=got[k]])
        sys.exit(1)
print('Matched',len(inputs),'role/star combinations across',len(roles),'rows')
