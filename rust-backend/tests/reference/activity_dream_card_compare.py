"""Compare Dreamland mission and card panel generation with the old server."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server.activities import event,reward
rng=random.Random(141);zone=datetime.timezone(datetime.timedelta(hours=7));cases=[];fields=['monthCardExpire','bigMonthCardExpire','yearCardExpire','weekCardExpire']
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);dt=datetime.datetime.fromtimestamp(now/1000,zone);day=dt.date().isoformat();week=(dt.date()-datetime.timedelta(days=dt.weekday())).isoformat()
 p={'privateActivities':{'daily':{'day':day},'weekly':{'week':week,'dreamTimes':rng.randrange(30)},'claims':{'dreamRollQuest':{week:rng.sample(range(3),rng.randrange(4))},'buyCard7day':{day:rng.sample(range(4),rng.randrange(5))}}},'activity':{'map':{'other':{}}}}
 for field in fields:p[field]=now+rng.choice((-1000,0,1000))
 cases.append({'now':now,'player':p})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);now=c['now'];dt=datetime.datetime.fromtimestamp(now/1000,zone);today=dt.replace(hour=0,minute=0,second=0,microsecond=0);week_start=today-datetime.timedelta(days=today.weekday());week_end=week_start+datetime.timedelta(days=7);end=today+datetime.timedelta(days=1);s=p['privateActivities'];day=s['daily']['day'];week=s['weekly']['week'];claims=s['claims'];reach={'dreamRollTimes':s['weekly']['dreamTimes']};specs=[(f'93x{v*10}',{'dreamRollTimes':v})for v in (5,10,20)];rows=[reward(desc,need,i in claims['dreamRollQuest'][week],reach)for i,(desc,need) in enumerate(specs)];panel=event('dreamRollQuest','login',int(week_start.timestamp()*1000),int(week_end.timestamp()*1000),reach,rows,isDream=True);panel['privateClaimPeriod']=week;p['activity']['map']['dreamRollQuest']=panel
 reach={key:p.get(key,0)for key in fields};specs=[(f'102x{amount}',{key:now})for key,amount in zip(fields,(50,100,150,25))];rows=[reward(desc,need,i in claims['buyCard7day'][day],reach)for i,(desc,need)in enumerate(specs)];panel=event('buyCard7day','buyGoods',int(today.timestamp()*1000),int(end.timestamp()*1000),reach,rows);panel['privateClaimPeriod']=day;p['activity']['map']['buyCard7day']=panel
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'Dreamland and card reward cases')
