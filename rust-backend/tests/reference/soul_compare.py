"""Soul upgrades and refund ledger against reference; Python is test-only."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import progression,team_actions,inventory
from server.profile import table,character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;rng=random.Random(800);rows=[r for r in table('role') if r['group']>=4];cases=[]
for _ in range(500):
 row=rng.choice(rows);star=rng.randint(1,20);role=character(row['kindId'],1,star);role['level']=rng.choice([49,50,100]);role['awakeLevel']=rng.randint(0,10);typ=rng.randint(1,9);limit=progression.rules()['soulMaxLevels'][str(star)][str(typ)];role['soulLevelMap'][str(typ)]=rng.randint(0,max(0,limit))
 items={str(i):{'idx':i,'kindId':k,'count':100000} for i,k in enumerate([31,32,33,34,35,36,37,38,39,41],1)}
 p={'coin':0,'gem':0,'costGem':0,'power':0,'team':{'roles':{'1':role},'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'lastIdx':10,'items':items},'friendshipUnlockMap':{},'guildSkill':{'attr':{}}}
 cases.append({'player':p,'args':{'teamIndex':'1','type':typ},'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);role=p['team']['roles']['1'];typ=str(c['args']['type']);row=inventory.entity(role['kindId']);level=role['soulLevelMap'][typ];got=json.loads(line)
 if role['level']<50 or level>=progression.rules()['soulMaxLevels'][str(role['star'])][typ]:assert got['player']==c['player'] and 'error' in got;continue
 team_actions.basis(p,role);cost=progression.rules()['soulCosts'][str(int(row['group']>=5))][typ][level]
 for kind,count in zip(cost['costItemIds'],cost['costItemCounts']):team_actions.spend(p,role,kind,count)
 role['soulLevelMap'][typ]=level+1;progression.learn_skills(role);progression.friendships(p);want={'player':p}
 if got!=want:raise AssertionError((c,got,want))
print('Matched',len(cases),'soul upgrades and guard cases')
