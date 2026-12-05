"""Compare bulk box opening and honour rewards; Python is test-only."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import item_actions,inventory
from server.rules import constants
from server.adventure import grant
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;item_actions.secrets.randbelow=lambda n:0
base={'coin':0,'gem':0,'honourPoint':12000,'honourReceivedMap':{},'power':0,'bag':{'lastIdx':3,'items':{}},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'shop':{}}
cases=[]
for level in range(1,17):cases.append({'player':copy.deepcopy(base),'action':'honour','level':level,'now':now})
for count in (1,5,500,1000):
 p=copy.deepcopy(base);p['bag']['items']={'1':{'idx':1,'kindId':351,'count':count,'dropListDesc':'101x2'},'2':{'idx':2,'kindId':351,'count':3,'dropListDesc':'121x3','selectCount':1},'3':{'idx':3,'kindId':351,'count':7,'dropListDesc':'124x1'}}
 cases.append({'player':p,'action':'all','now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);result={}
 if c['action']=='honour':
  level=c['level'];result=grant(p,item_actions.description(constants('server.HONOUR.CONSTS.LEVEL_REWARD_MAP')[str(level)]));p['honourReceivedMap'][str(level)]=True
 else:
  total=0
  for item in list(p['bag']['items'].values()):
   cfg=item_actions.box_config(item)
   if inventory.active(item) and inventory.entity(item['kindId'])['type']=='box' and not cfg.get('selectCount') and (cfg.get('dropListDesc') or cfg.get('rdDropListDesc')):
    amount=min(item['count'],1000-total)
    if not amount:break
    for k,v in item_actions.use(p,item,amount).items():result[k]=result.get(k,0)+v
    total+=amount
 got=json.loads(line);want={'player':p,'result':result}
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'bulk box and honour reward cases')
c=copy.deepcopy(cases[0]);c['player']['honourReceivedMap']['1']=True
r=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(r.stdout);assert got['player']==c['player'] and 'error' in got,got
print('Repeated honour claim preserves the player')
