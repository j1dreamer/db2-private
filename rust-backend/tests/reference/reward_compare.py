"""Reward grant compatibility against an isolated reference checkout; test-only."""
import copy,json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,adventure
rng=random.Random(42);now=1760000000000;inventory.time.time=lambda:now/1000
item_ids=[k for k,v in inventory.entities().items() if v['type'] not in ('capsule','starSign','role') and k not in (1,351)]
cases=[]
for i in range(350):
 p={'level':rng.randint(1,90),'experience':0,'nextLevelExp':1,'actionPoint':60,'timesMaxMap':{'actionPoint':61,'skillPoint':10},'vip':{'level':0,'topUpGem':0},'coin':100,'gem':100,'bag':{'lastIdx':0,'items':{}},'team':{'roles':{}},'shop':{}}
 rewards=[{'entityId':k,'count':rng.randint(1,10000) if k in (98,99,100,101,102) else rng.randint(1,3),'extra':{}} for k in rng.sample([98,99,100,101,102]+rng.sample(item_ids,3),4)]
 cases.append({'player':p,'rewards':rewards,'now':now})
result=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=result.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),result.stderr)
for case,line in zip(cases,lines):
 p=copy.deepcopy(case['player']);out=adventure.grant(p,case['rewards']);got=json.loads(line);want={'player':p,'result':out}
 if got!=want:raise AssertionError((case,want,got))
print('Matched',len(cases),'mixed reward batches')
# A valid currency reward followed by an unsupported hero must not partly commit.
p=copy.deepcopy(cases[0]['player']);bad={'player':p,'rewards':[{'entityId':101,'count':50,'extra':{}},{'entityId':100101,'count':1,'extra':{}}],'now':now}
run=subprocess.run([probe,str(root/'tables')],input=json.dumps(bad)+'\n',text=True,capture_output=True,check=True)
got=json.loads(run.stdout);assert got['player']==p and got['error'].startswith('UnsupportedRole'),got
print('Unsupported role rolls back the complete batch')
