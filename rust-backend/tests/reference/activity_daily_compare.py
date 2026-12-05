"""Compare daily/weekly state and base activity panel with existing server rules."""
import copy, datetime, json, random, subprocess, sys
from pathlib import Path
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server.activities import event, reward
rng=random.Random(313);cases=[];zone=datetime.timezone(datetime.timedelta(hours=7))
for _ in range(300):
 now=rng.randrange(1_650_000_000_000,1_900_000_000_000);dt=datetime.datetime.fromtimestamp(now/1000,zone);day=dt.date().isoformat();week=(dt.date()-datetime.timedelta(days=dt.weekday())).isoformat()
 daily={'day':day if rng.choice((0,1)) else '2000-01-01','filled':rng.randrange(30),'spGem':2,'dial':{},'repeat':{}}
 weekly={'week':week if rng.choice((0,1)) else '2000-01-03','loginDays':[],'filled':0,'score':{'scorePoint1':rng.randrange(50)},'boxes':{},'dream':{'curPos':3,'logs':[]},'dreamTimes':3,'spLuck':0,'spTimes':0}
 if rng.choice((0,1)):weekly['recruitScoreV2']=True
 state={'daily':daily,'weekly':weekly,'claims':{'task_active':{day:rng.sample(range(5),rng.randrange(6))}}}
 if rng.choice((0,1)):state['managedDream']={'cycle':'12','dream':{'curPos':9,'logs':[]},'times':7}
 cases.append({'now':now,'managed':rng.choice((None,12,13)),'player':{'task':{'dailyActivePoint':rng.randrange(150)},'privateActivities':state,'activity':{'map':{'other':{}}}}})
proc=subprocess.run([sys.argv[2]],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);now=c['now'];dt=datetime.datetime.fromtimestamp(now/1000,zone);today=dt.replace(hour=0,minute=0,second=0,microsecond=0);day=today.date().isoformat();week=(today-datetime.timedelta(days=today.weekday())).date().isoformat();s=p['privateActivities'];d=s.setdefault('daily',{})
 if d.get('day')!=day:d.clear();d.update(day=day,filled=0,spGem=0,dial={},repeat={})
 w=s.setdefault('weekly',{})
 if w.get('week')!=week:w.clear();w.update(week=week,loginDays=[],filled=0,score={},boxes={},dream={'curPos':0,'logs':[]},dreamTimes=0,spLuck=0,spTimes=0)
 if not w.get('recruitScoreV2'):
  if 'scorePoint1' in w.get('score',{}):w['score']['scorePoint1']*=10
  w['recruitScoreV2']=True
 if c['managed'] is not None:
  m=s.setdefault('managedDream',{});cycle=str(c['managed'])
  if m.get('cycle')!=cycle:m.clear();m.update(cycle=cycle,dream={'curPos':0,'logs':[]},times=0)
  w['dream']=m['dream'];w['dreamTimes']=m['times']
 if day not in w['loginDays']:w['loginDays'].append(day)
 claims=s.setdefault('claims',{}).get('task_active',{}).get(day,[]);active=min(100,p['task']['dailyActivePoint']+d.get('filled',0));reach={'taskActivePoint':active}
 specs=[(f'113x3,20001x50,121x30,124x30,{letter}x3',{'taskActivePoint':v}) for v,letter in zip((20,40,60,80,100),(125,145,151,157,125))]
 panel=event('task_active','taskActive',int(today.timestamp()*1000),int((today+datetime.timedelta(days=1)).timestamp()*1000),reach,[reward(desc,need,i in claims,reach)for i,(desc,need)in enumerate(specs)]);panel['privateClaimPeriod']=day;panel['advanced']={'reachMap':{'buyGoodsId_604_times':0},'rewards':[]};p['activity']['map']['task_active']=panel
 assert json.loads(line)=={'player':p},(c,json.loads(line),p)
print('Matched',len(cases),'daily and weekly activity state cases')
