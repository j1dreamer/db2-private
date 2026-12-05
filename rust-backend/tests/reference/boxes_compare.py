"""Compare fixed, random and selectable box contents against reference; test-only."""
import copy,json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import item_actions,inventory
from server.bag_actions import take_index
now=1760000000000;inventory.time.time=lambda:now/1000;item_actions.secrets.randbelow=lambda n:0
cases=[]
for mode in ('open','indices','counts'):
 for count in (1,2,3):
  for desc in ('101x5,124x3','100101_star_3x1,121x4','125x5,145x10'):
   item={'idx':1,'kindId':351,'count':3,'kindName':'test','desc':'test','imgId':351,'color':7,'dropListDesc':desc}
   if mode=='open':item['rdDropListDesc']='121x2_R1,124x1_W0.5,125x2_W0.5'
   else:item['selectCount']=1
   p={'coin':10,'power':0,'bag':{'lastIdx':1,'items':{'1':item}},'team':{'roles':{},'friendshipAttr':{'hp':1},'titleAttr':{}},'shop':{}}
   cases.append({'mode':mode,'index':1,'count':count,'now':now,'player':p,'choices':([0] if mode=='indices' else [[0,count]] if mode=='counts' else [])})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);item=p['bag']['items']['1']
 if c['mode']=='open':result=item_actions.use(p,item,c['count'])
 else:
  choices=item_actions.description(item['dropListDesc']);picked=[{**choices[0],'count':choices[0]['count']*c['count']}];take_index(p,1,c['count']);awarded=item_actions.grant_box_rewards(p,picked);result={'boxOpenedCount':c['count'],'boxRemainingCount':p['bag']['items'].get('1',{}).get('count',0)}
  if awarded:result['entityCountMap']=awarded
 got=json.loads(line);want={'player':p,'result':result}
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'box operations')
# Invalid choice must not consume the box or grant partial rewards.
c=copy.deepcopy(cases[-1]);c['choices']=[[999,c['count']]]
r=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(r.stdout)
assert got['player']==c['player'] and got['error'].startswith('InvalidChoice'),got
print('Invalid choice leaves inventory unchanged')
