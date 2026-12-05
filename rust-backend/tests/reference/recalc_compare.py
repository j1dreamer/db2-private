"""Compare upgraded/equipped role stat calculations; Python reference is test-only."""
import copy,json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,progression
from server.profile import character,table
from server.rules import constants
rng=random.Random(94);roles=table('role');entities=inventory.entities();bytype={t:[k for k,v in entities.items() if v['type']==t] for t in ('stone','artifact','fruit','capsule','starSign')};train=constants('server.ROLE.CONSTS.TRAIN_ITEM_IDS_MAP');cases=[]
for n in range(400):
 row=rng.choice(roles);r=character(row['kindId'],1,rng.randint(1,20));r['level']=rng.randint(1,200);r['awakeLevel']=rng.randint(0,20)
 for e in r['equipments'].values():e['level']=rng.randint(1,100)
 r['skills'][str(row['skillIds'][0])]['level']=rng.randint(1,20)
 r['awakeSkills']={'1':{'kindId':1,'level':rng.randint(1,10)}};r['evolveSkillIds']=[1]*rng.randint(0,4)
 for k in r['soulLevelMap']:r['soulLevelMap'][k]=rng.randint(0,10)
 r['trainLevelMap']={k:rng.randint(0,len(v)) for k,v in list(train.items())[:3]}
 for typ in ('stone','artifact','fruit','capsule'):
  item=inventory.model(rng.choice(bytype[typ]));
  if typ in ('artifact','fruit'):item['star']=rng.randint(1,10)
  r['equipments'][typ+'Item']=item
 signs=rng.choice(bytype['starSign']);same=rng.choice((True,False))
 for i in range(1,5):r['equipments']['starSignItem_'+str(i)]=inventory.model(signs if same else rng.choice(bytype['starSign']))
 p={'team':{'roles':{'1':r},'friendshipAttr':{'hp':rng.randint(0,100),'atk':2},'titleAttr':{'critRate':0.04}},'guildSkill':{'attr':{'hp':10,'def':3}},'power':0}
 cases.append({'player':p})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);progression.recalculate(p,p['team']['roles']['1']);got=json.loads(line);want={'player':p}
 if got!=want:
  if 'player' in got:
   a=want['player']['team']['roles']['1'];b=got['player']['team']['roles']['1'];print('DIFF',[(k,a[k],b.get(k)) for k in a if a[k]!=b.get(k)])
  raise AssertionError((got.get('error'),c))
print('Matched',len(cases),'fully equipped role recalculations')
