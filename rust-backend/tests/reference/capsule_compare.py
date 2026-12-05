"""Capsule operations against reference checkout; Python used only in tests."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,bag_actions
from server.state import consume
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;inventory.secrets.randbelow=lambda n:0
base={'coin':100000000,'bag':{'lastIdx':0,'items':{}},'team':{'roles':{}},'shop':{}}
cases=[]
for kind in range(60001,60007):
 for draw in (0,1,29,50,99,9999):
  p=copy.deepcopy(base);item=inventory.model(kind);item['idx']=1;p['bag']={'lastIdx':2,'items':{'1':item,'2':{'idx':2,'kindId':60007,'count':5000}}}
  cases.append({'player':p,'action':'resetCapsule','args':{'bagIndex':1},'now':now,'draw':draw})
  for save in (False,True):
   q=copy.deepcopy(p);q['bag']['items']['1']['cacheSkillInfo']={'critRate':{'level':1}}
   cases.append({'player':q,'action':'saveResetCapsule','args':{'bagIndex':1,'isSave':save},'now':now,'draw':draw})
for kind in range(60002,60007):
 for draw in (0,1,50,99):
  p=copy.deepcopy(base);count=3 if kind==60006 else 5;items={}
  for i in range(count):item=inventory.model(kind-1);item['idx']=i+1;items[str(i+1)]=item
  if kind==60006:items['4']={'idx':4,'kindId':60008,'count':1}
  p['bag']={'lastIdx':len(items),'items':items};cases.append({'player':p,'action':'composeCapsule','args':{'capsuleId':kind,'bagIndexs':list(items)},'now':now,'draw':draw})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 inventory.secrets.randbelow=lambda n:min(c['draw'],n-1);p=copy.deepcopy(c['player']);a=c['action'];args=c['args'];out={}
 if a=='resetCapsule':
  item=p['bag']['items']['1']
  for k,v in bag_actions.capsule_cost(item['kindId']).items():consume(p,k,v)
  item['cacheSkillInfo']=inventory.capsule_skills(item['kindId'])
 elif a=='saveResetCapsule':
  item=p['bag']['items']['1']
  if args['isSave']:item['skillInfo']=item['cacheSkillInfo']
  item['cacheSkillInfo']={}
 else:
  kind=args['capsuleId'];cost=bag_actions.capsule_cost(kind,True);consume(p,101,cost[101])
  for key in args['bagIndexs']:bag_actions.take_index(p,key)
  out=bag_actions.reward(p,kind)
 got=json.loads(line);want={'player':p,'result':out}
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'capsule reset/save/compose cases')
c=copy.deepcopy(cases[-1]);c['args']['bagIndexs'][-1]=c['args']['bagIndexs'][0]
r=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(r.stdout);assert got['player']==c['player'] and 'error' in got,got
print('Duplicate material slot leaves player unchanged')
