"""Differential task refresh with synthetic SQLite counters and player states; test-only."""
import copy,json,random,sqlite3,subprocess,sys,time,datetime
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import tasks
from server.profile import character,table
rng=random.Random(104);now=int(time.time()*1000);day=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7))).date().isoformat();cases=[]
class Store:
 def __init__(self):
  self.db=sqlite3.connect(':memory:');self.db.row_factory=sqlite3.Row;self.db.executescript('CREATE TABLE task_counters(player INTEGER,name TEXT,period TEXT,value INTEGER);CREATE TABLE task_claims(player INTEGER,task INTEGER,period TEXT);')
rows=[r for r in table('task') if r.get('kindId')];role_ids=[r['kindId'] for r in table('role')];stone=next(r['kindId'] for r in table('entity') if r.get('type')=='stone')
for index in range(80):
 roles={}
 for i in range(rng.randint(1,5)):
  role=character(rng.choice(role_ids),i+1,rng.randint(1,10));role['level']=rng.randint(1,100)
  for equip in role['equipments'].values():equip['level']=rng.randint(1,70)
  roles[str(i+1)]=role
 counters={k:rng.randint(0,10) for k in ('dailyPointTimes','dailyArenaTimes','skillLevel','composeRoleTimes','dailyMapType2Times','useItem21003Count')}
 claims=[]
 for row in rng.sample(rows,40):claims.append([row['kindId'],day if row['type']==2 else '*'])
 p={'id':1,'privateDay':day,'level':rng.randint(1,100),'power':rng.randint(0,1000000),'guildLevel':rng.randint(0,10),'team':{'roles':roles},'vip':{'level':rng.randint(0,16)},'bag':{'items':{'1':{'kindId':stone,'count':rng.randint(1,4)}}},'smapStarMap':{'1':{'101':{'1001':rng.randint(0,3)}},'2':{}},'task':{'dailyActivePoint':rng.randint(0,200),'weeklyActivePoint':0,'main':{},'daily':{},'achievement':{}},'weekCardExpire':now+(10000 if index%2 else -1)}
 cases.append({'player':p,'counters':counters,'claims':claims,'now':now})
proc=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True)
lines=proc.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),proc.stderr)
for c,line in zip(cases,lines):
 st=Store();st.db.executemany('INSERT INTO task_counters VALUES (1,?,?,?)',[(k,day if k.startswith('daily') else '*',v) for k,v in c['counters'].items()]);st.db.executemany('INSERT INTO task_claims VALUES (1,?,?)',c['claims']);p=copy.deepcopy(c['player']);changed=tasks.refresh(st,p);want={'task':p['task'],'changed':changed};got=json.loads(line)
 if got!=want:
  print('DIFF',[(k,want['task'].get(k),got.get('task',{}).get(k)) for k in want['task'] if want['task'].get(k)!=got.get('task',{}).get(k)][:1]);raise AssertionError((c,got.get('error')))
print('Matched',len(cases),'task refresh cases across',len(rows),'task rows')
