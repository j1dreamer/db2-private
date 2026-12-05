"""Compare unlock validation and resulting attributes with the existing backend."""
import copy,json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import progression
from server.profile import table,character
rng=random.Random(551);byclass={}
for r in table('role'):byclass.setdefault(r['classId'],r['kindId'])
cases=[]
for row in table('friendship'):
 req=row['requiredClassIds']
 if any(c not in byclass for c in req):continue
 for mode in ('new','finish','duplicate','missing','invalid'):
  roles={str(i):character(byclass[c],i,rng.randint(1,10)) for i,c in enumerate(req,1) if not(mode=='missing' and i==len(req))}
  unlock={str(c):True for c in req[1:]} if mode=='finish' else ({str(req[0]):True} if mode=='duplicate' else {})
  p={'team':{'roles':roles,'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'friendshipUnlockMap':{str(row['kindId']):unlock},'guildSkill':{'attr':{}},'power':0}
  cases.append({'player':p,'args':{'friendShipId':row['kindId'],'classId':0 if mode=='invalid' else req[0]}})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
entities={r['kindId']:r for r in table('role')}
rows={r['kindId']:r for r in table('friendship')}
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);args=c['args'];row=rows.get(args['friendShipId']);cls=args['classId'];owned={entities[r['kindId']]['classId'] for r in p['team']['roles'].values()};mapping=p['friendshipUnlockMap'].get(str(args['friendShipId']),{})
 if cls<1 or not row or cls not in row['requiredClassIds'] or not set(row['requiredClassIds'])<=owned or mapping.get(str(cls)):
  want={'error':True,'player':p}
 else:
  mapping[str(cls)]=True;progression.friendships(p);want={'player':p}
 got=json.loads(line)
 if got!=want:raise AssertionError((args,got,want))
print('Matched',len(cases),'friendship unlock cases')
