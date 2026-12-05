"""Compare the base login reward panel to the existing server generator."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server.activities import event,reward
rng=random.Random(592);zone=datetime.timezone(datetime.timedelta(hours=7));cases=[]
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);local=datetime.datetime.fromtimestamp(now/1000,zone);week=(local.date()-datetime.timedelta(days=local.weekday())).isoformat();claims=rng.sample(range(14),rng.randrange(15))
 p={'buyGoodsTimesMap':{'1':rng.randrange(3)},'privateActivities':{'weekly':{'week':week,'loginDays':[str(i) for i in range(rng.randrange(8))],'filled':rng.randrange(5)},'claims':{'privateLogin':{week:claims}}},'activity':{'map':{'other':{}}}}
 cases.append({'now':now,'player':p})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);local=datetime.datetime.fromtimestamp(c['now']/1000,zone);today=local.replace(hour=0,minute=0,second=0,microsecond=0);start=today-datetime.timedelta(days=today.weekday());end=start+datetime.timedelta(days=7);w=p['privateActivities']['weekly'];week=w['week'];claimed=p['privateActivities']['claims']['privateLogin'][week];reach={'loginDays2':min(7,len(w['loginDays'])+w['filled']),'buyGoods_1':int(p['buyGoodsTimesMap'].get('1',0)>0)}
 specs=[('94x1',{'loginDays2':i})for i in range(1,8)]+[('95x1',{'loginDays2':i,'buyGoods_1':1})for i in range(1,8)];panel=event('privateLogin','loginTopUp',int(start.timestamp()*1000),int(end.timestamp()*1000),reach,[reward(desc,need,i in claimed,reach)for i,(desc,need) in enumerate(specs)],isUnlockMore=True);panel['privateClaimPeriod']=week
 for row in panel['rewards'][7:]:row['isAdvanced']=True
 p['activity']['map']['privateLogin']=panel
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'weekly login panel cases')
