"""Compare combat input preparation and record validation against current server."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import battle,inventory
from server.profile import character,table
from server.rules import constants
now=1700000000000;inventory.time.time=lambda:now/1000;rng=random.Random(41)
ship=table('ship')[0];roles=table('role');cases=[]
for n in range(110):
 selected=rng.sample(roles,5);players={str(i):character(r['kindId'],i,rng.randint(1,5)) for i,r in enumerate(selected,1)}
 p={'id':1,'team':{'roles':players},'bag':{'items':{'12':{'kindId':ship['kindId'],'attr':{'hp':30.5,'atk':4,'def':2,'mdef':1},'star':2,'level':4,'skillLevel':2},'13':{'kindId':ship['kindId'],'attr':{'hp':9,'atk':1},'expireTime':now-1}}}}
 indices=rng.choice([[1,2,3],['01','2'],[1,1],[],[1,2,3,4,5],[9],['x']]);ships=rng.choice([[],[12],['12'],[13],[12,12]])
 cases.append({'mode':'team','player':p,'indices':indices,'ships':ships,'now':now})
# Exercise suit deduplication, increasing ranks and skills excluded from deduplication.
suit_map=constants('server.STAR_SIGN.CONSTS.ATTR_NAME_SUIT_SKILL_IDS_MAP')
for ids in suit_map.values():
 if not ids:continue
 p={'id':1,'team':{'roles':{}},'bag':{'items':{}}}
 for i,suit in enumerate((ids[0],ids[-1],ids[0]),1):
  role=character(100101,i);role['equipments']['starSignSkillId']=suit;p['team']['roles'][str(i)]=role
 cases.append({'mode':'team','player':p,'indices':[1,2,3],'ships':[],'now':now})
for value in ({},{'1':[{'teamId':1,'skillId':1}]},{'0':[]},{'10001':[]},{'a':[]},{'2':[{'teamId':3,'skillId':1}]},{'2':[{'teamId':1,'skillId':0}]},{'4':[{'teamId':2,'skillId':500}]},[],{'3':[{}]*101}):cases.append({'mode':'records','records':value})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 try:
  if c['mode']=='team':want={'team':battle.build_team(c['player'],c['indices'],c['ships'])}
  else:battle.validate_records(c['records']);want={'ok':True}
 except ValueError:want={'error':True}
 got=json.loads(line)
 if got!=want:raise AssertionError((c,got,want))
print('Matched',len(cases),'combat input and record validation cases')
