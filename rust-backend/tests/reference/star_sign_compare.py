"""Compare star sign actions with isolated reference; Python is test-only."""
import copy,json,math,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,bag_actions
from server.state import consume
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;inventory.secrets.randbelow=lambda n:0
cases=[]
for kind,row in inventory.entities().items():
 if row['type']!='starSign':continue
 for level in range(1,11):
  for draw in (0,1,99):
   item=inventory.model(kind);item.update(idx=1,level=level,attrValue=0.123456789123)
   soul=bag_actions.STAR_SOUL[row['extra']['attr']];p={'bag':{'lastIdx':3,'items':{'1':item,'2':{'idx':2,'kindId':soul,'count':1000},'3':{'idx':3,'kindId':61001,'count':1000}}},'shop':{}}
   cases.append({'player':p,'action':'upgradeStarSign','args':{'bagIndex':1},'now':now,'draw':draw})
  p={'bag':{'lastIdx':1,'items':{'1':item}},'shop':{}};cases.append({'player':p,'action':'decomposeStarSign','args':{'bagIndexs':[1]},'now':now,'draw':0})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 inventory.secrets.randbelow=lambda n:min(c['draw'],n-1);p=copy.deepcopy(c['player']);item=p['bag']['items']['1'];row=inventory.entity(item['kindId']);level=item['level'];color=row['extra']['color'];soul=bag_actions.STAR_SOUL[row['extra']['attr']];got=json.loads(line)
 if c['action']=='upgradeStarSign':
  if level>=10:assert got['player']==c['player'] and 'error' in got;continue
  consume(p,soul,bag_actions.STAR_SOUL_COUNTS[color-1][level-1]);consume(p,61001,bag_actions.STAR_STONE_COUNTS[color-1][level-1]);item['attrValue']=round(item['attrValue']+inventory.star_growth(row),12);item['level']+=1;out={}
 else:
  amounts={61002:[2,4,8,16,30][color-1],soul:math.ceil(sum(bag_actions.STAR_SOUL_COUNTS[color-1][:level-1])/2),61001:math.ceil(sum(bag_actions.STAR_STONE_COUNTS[color-1][:level-1])/2)}
  bag_actions.take_index(p,1);out={}
  for k,v in amounts.items():
   if v:out.update(bag_actions.reward(p,k,v))
 want={'player':p,'result':out}
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'star sign upgrade and decomposition cases')
