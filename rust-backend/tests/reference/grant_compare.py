import sys,os,json,subprocess,random,copy
from pathlib import Path
root = Path(sys.argv[1]).resolve()
probe = sys.argv[2]
sys.path.insert(0, str(root))
from server import inventory
rows=inventory.entities(); rng=random.Random(77); now=1760000000000
candidates=[(k,v) for k,v in rows.items() if v['type'] not in ('capsule','starSign') and k!=351]
samples=rng.sample(candidates, min(1000,len(candidates)))
cases=[]
for kind,row in samples:
    for case in range(2):
        player={'bag':{'lastIdx':3,'items':{'2':{'kindId':kind,'count':1},'3':{'kindId':124,'count':4}}},'shop':{}}
        extra={}
        if row['type'] in ('artifact','fruit','ship') and case==1:extra['star']=rng.randint(1,10)
        if case==1:extra['expireTime']=now+1000000
        cases.append({'player':player,'kind':kind,'count':rng.randint(1,4),'extra':extra,'now':now})
inventory.time.time=lambda:now/1000
p=subprocess.run([probe, str(root / 'tables')],input=''.join(json.dumps(x)+'\n' for x in cases),text=True,capture_output=True,check=True)
outputs=p.stdout.splitlines();assert len(outputs)==len(cases),(len(outputs),len(cases),p.stderr)
for case,line in zip(cases,outputs):
    got=json.loads(line);player=copy.deepcopy(case['player'])
    try:inventory.insert(player,case['kind'],case['count'],case['extra']);want={'ok':player}
    except Exception as e:print('reference error',case,e);sys.exit(1)
    if got!=want:print('MISMATCH',json.dumps(case),json.dumps(want),json.dumps(got));sys.exit(1)
print('Matched',len(cases),'inventory insertions from',len(samples),'kinds')
