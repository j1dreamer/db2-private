"""Composition parity against a reference checkout; Python is test-only."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import bag_actions,inventory
from server.profile import table
from server.state import consume,stack_count
from server.gameplay import add_reward
now=int(time.time()*1000);inventory.time.time=lambda:now/1000
base={'coin':100000000,'gem':0,'costGem':0,'power':0,'bag':{'lastIdx':0,'items':{}},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'shop':{}}
cases=[]
for typ in ('artifact','fruit','ship'):
 for row in table(typ):
  p=copy.deepcopy(base);p['bag']={'lastIdx':1,'items':{'1':{'idx':1,'kindId':row['fragmentId'],'count':1000}}}
  cases.append({'player':p,'action':'compose'+typ.title(),'args':{'fragmentId':row['fragmentId']},'now':now})
for row in table('soul'):
 if row['star'] not in (1,2,3):continue
 p=copy.deepcopy(base);p['bag']={'lastIdx':1,'items':{'1':{'idx':1,'kindId':row['kindId'],'count':1000}}}
 cases.append({'player':p,'action':'composeRole','args':{'classId':row['classId']},'now':now})
for kind,row in inventory.entities().items():
 if row['type']!='stone' or not row.get('requiredIds'):continue
 for all in (False,True):
  p=copy.deepcopy(base);p['bag']={'lastIdx':len(row['requiredIds']),'items':{str(i+1):{'idx':i+1,'kindId':k,'count':5000} for i,k in enumerate(row['requiredIds'])}}
  cases.append({'player':p,'action':'composeItem','args':{'kindId':kind,'isAll':all},'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);action=c['action'];args=c['args']
 if action in ('composeArtifact','composeFruit','composeShip'):out=bag_actions.compose_fragment(p,action[7:].lower(),args['fragmentId'])
 elif action=='composeRole':
  soul=next(r for r in table('soul') if r['classId']==args['classId']);star=soul['star'];consume(p,soul['kindId'],[0,10,30,60][star]);consume(p,101,[0,1000,35000,120000][star]);out=add_reward(p,{'entityId':soul['roleId'],'count':1,'extra':{'star':star}})
 else:
  row=inventory.entity(args['kindId']);n=min(stack_count(p,k)//v for k,v in zip(row['requiredIds'],row['requiredCounts']));n=min(n,p['coin']//row['requiredCoin']) if row['requiredCoin'] else n;n=min(n,1000 if args['isAll'] else 1)
  for k,v in zip(row['requiredIds'],row['requiredCounts']):consume(p,k,v*n)
  consume(p,101,row['requiredCoin']*n);out=bag_actions.reward(p,args['kindId'],n)
 want={'player':p,'result':out};got=json.loads(line)
 if got!=want:raise AssertionError((c,want,got))
print('Matched',len(cases),'composition cases')
c=copy.deepcopy(cases[0]);c['player']['coin']=0
r=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(r.stdout);assert got['player']==c['player'] and 'error' in got,got
print('Insufficient resources leave the player unchanged')
