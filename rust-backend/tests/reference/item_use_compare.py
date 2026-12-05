"""Item usage compared with the reference implementation; test-only."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import item_actions,inventory
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;item_actions.secrets.randbelow=lambda n:0
kinds=[k for k,v in inventory.entities().items() if v['type'] in ('title','frame','chatSkin')]+[21001,21002,21003,22001,23001,23002]
cases=[]
for k in kinds:
 for count in ([1] if k not in (23001,23002) else [60,120]):
  p={'coin':0,'gem':0,'actionPoint':60,'skillPoint':10,'power':0,'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':k,'count':count}}},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'shop':{},'titleInfoMap':{},'frameIds':[],'chatSkinIds':[]}
  cases.append({'player':p,'count':count,'now':now})
proc=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),proc.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);out=item_actions.use(p,p['bag']['items']['1'],c['count']);want={'player':p,'result':out};got=json.loads(line)
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'consumable and cosmetic usage cases')
# Invalid amount and already unlocked cosmetic leave the player untouched.
for c in (dict(copy.deepcopy(cases[-1]),count=61),copy.deepcopy(cases[0])):
 if c['count']==1:c['player']['titleInfoMap'][str(inventory.entity(c['player']['bag']['items']['1']['kindId'])['extra']['imgId'])]={'expireTime':0}
 out=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(out.stdout);assert got['player']==c['player'] and 'error' in got,got
print('Invalid usage preserves the player')
