"""Compare save-gem and selectable panels with the existing activity generator."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import liveops
from server.activities import event,reward,SELECT
rng=random.Random(802);zone=datetime.timezone(datetime.timedelta(hours=7));cases=[]
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);local=datetime.datetime.fromtimestamp(now/1000,zone);day=local.date().isoformat();state={'daily':{'day':day},'saved':rng.choice((0,1000)),'claims':{'saveGemUpgradeLevel':{'lifetime':rng.sample(range(4),rng.randrange(5))},'saveGemUpgradeLevelFree':{day:rng.sample(range(3),rng.randrange(4))},'privateSelect':{'lifetime':rng.sample(range(1),rng.randrange(2))}}}
 if rng.choice((True,False)):state['selected']=rng.randrange(3)
 configs={'saveGemUpgradeLevel':{},'saveGemUpgradeLevelFree':{},'privateSelect':{}}
 if rng.choice((True,False)):configs['saveGemUpgradeLevel']['extraTiers']=[{'needMap':{'playerLevel':30},'items':[{'entityId':121,'count':2,'extra':{}}]}]
 if rng.choice((True,False)):configs['saveGemUpgradeLevelFree']['tierNeeds']=[{'saveGemUpgradeLevelCount':rng.randrange(2)}]
 if rng.choice((True,False)):configs['privateSelect']['options']={'choices':[[{'entityId':121,'count':i,'extra':{}}]for i in (1,2,3)]}
 p={'level':rng.randrange(1,101),'privateActivities':state,'activity':{'map':{},'dream':{'activityItem':{}}}};cases.append({'now':now,'configs':configs,'player':p})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);state=p['privateActivities'];day=state['daily']['day'];dt=datetime.datetime.fromtimestamp(c['now']/1000,zone);start=dt.replace(hour=0,minute=0,second=0,microsecond=0);end=start+datetime.timedelta(days=1);maps=p['activity']['map'];saved=state['saved'];level=p['level'];claims=state['claims']
 reach={'saveGemUpgradeLevelSaveGem':saved,'playerLevel':level};specs=[('102x600',{'saveGemUpgradeLevelSaveGem':1000,'playerLevel':v})for v in (20,40)];panel=event('saveGemUpgradeLevel','saveGemUpgradeLevel',-1,-1,reach,[reward(desc,need,i in claims['saveGemUpgradeLevel']['lifetime'],reach)for i,(desc,need)in enumerate(specs)],needSaveGem=1000,needVip=0);panel['privateClaimPeriod']='lifetime';maps['saveGemUpgradeLevel']=panel
 reach={'saveGemUpgradeLevelCount':int(saved==1000)};panel=event('saveGemUpgradeLevelFree','saveGemUpgradeLevelFree',int(start.timestamp()*1000),int(end.timestamp()*1000),reach,[reward('119x1',{'saveGemUpgradeLevelCount':1},0 in claims['saveGemUpgradeLevelFree'][day],reach)],match='saveGemUpgradeLevel');panel['privateClaimPeriod']=day;maps['saveGemUpgradeLevelFree']=panel
 selected=state.get('selected');reach={'selected':int(selected is not None)};panel=event('privateSelect','selectDropList',-1,-1,reach,[reward(SELECT[selected]if selected is not None else SELECT[0],{'selected':1},0 in claims['privateSelect']['lifetime'],reach)],selectDropListDescs=SELECT,selectDropIdxs=[]if selected is None else [selected]);panel['privateClaimPeriod']='lifetime';maps['privateSelect']=panel
 cfgs=c['configs']
 def configured(_store,name):return cfgs.get(name,{})
 def is_open(store,name,now=None):return configured(store,name).get('enabled',True)
 with patch.object(liveops,'configured',configured),patch.object(liveops,'is_open',is_open),patch.object(liveops,'apply_custom',lambda *args:None),patch.object(liveops.time,'time',lambda:c['now']/1000):liveops.apply(None,p)
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'save-gem and selectable activity cases')
