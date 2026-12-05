"""Task claim differential tests. The Python reference is test-only."""
import contextlib,copy,datetime,json,sqlite3,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import tasks,inventory
from server.profile import character
now=int(time.time()*1000);day=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7))).date().isoformat()
class Store:
 def __init__(self,p,counters,claims,custom=None):
  self.p=copy.deepcopy(p);self.db=sqlite3.connect(':memory:');self.db.row_factory=sqlite3.Row
  self.db.executescript('CREATE TABLE task_counters(player INTEGER,name TEXT,period TEXT,value INTEGER);CREATE TABLE task_claims(player INTEGER,task INTEGER,period TEXT,PRIMARY KEY(player,task,period));CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);')
  self.db.executemany('INSERT INTO task_counters VALUES(1,?,?,?)',[(k,day if k.startswith('daily') else '*',v) for k,v in counters.items()]);self.db.executemany('INSERT INTO task_claims VALUES(1,?,?)',claims)
  if custom is not None:self.db.execute("INSERT INTO ops_records VALUES('economy:dailyActiveRewards',?,1,0)",(json.dumps(custom),))
  self.db.commit()
 @contextlib.contextmanager
 def transaction(self):
  with self.db:yield
 def player(self,account):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):pass
role=character(100101,1);p={'id':1,'privateDay':day,'level':100,'experience':0,'nextLevelExp':1,'power':100,'coin':0,'gem':0,'actionPoint':60,'timesMaxMap':{'actionPoint':160,'skillPoint':10},'vip':{'level':0,'topUpGem':0},'team':{'roles':{'1':role},'friendshipAttr':{},'titleAttr':{}},'bag':{'lastIdx':0,'items':{}},'smapStarMap':{'1':{},'2':{}},'shop':{},'task':{'main':{},'daily':{},'achievement':{},'dailyActivePoint':1000,'weeklyActivePoint':1000,'achievementPoint':0,'receivedPointMap':{'daily':{},'weekly':{}}},'privateLocalBoosts':{'6':{'day':day,'expires':now+60000}}}
counters={k:100 for k in ('dailyPointTimes','dailyArenaTimes','dailyExpeditionTimes','dailyMapType2Times','dailyMapType3Times','dailyMapType4Times','dailyUpgradeSkillTimes')};st=Store(p,counters,[]);tasks.refresh(st,p)
cases=[]
for tid in (2001,2002,2004,2005,2006,2010):
 for boost in (False,True):cases.append({'player':copy.deepcopy(p),'counters':counters,'claims':[],'route':'logic.playerHandler.receiveTaskAward','args':{'taskId':tid,'isAd':boost},'now':now})
for typ,points in [('daily',(30,80,120)),('weekly',(500,850,1000))]:
 for point in points:
  for form in (point,str(point)):cases.append({'player':copy.deepcopy(p),'counters':counters,'claims':[],'route':'logic.playerHandler.receiveTaskActiveAward','args':{'type':typ,'point':form},'now':now})
custom={'30':[{'entityId':121,'count':99,'extra':{}}]};cases.append({'player':copy.deepcopy(p),'counters':counters,'claims':[],'route':'logic.playerHandler.receiveTaskActiveAward','args':{'type':'daily','point':30},'now':now,'custom':custom})
proc=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),proc.stderr)
for c,line in zip(cases,lines):
 st=Store(c['player'],c['counters'],c['claims'],c.get('custom'));result=tasks.handle(st,1,c['route'],c['args']);want={'player':st.p,'result':result};got=json.loads(line)
 if got!=want:
  print('case',c['args']);print('response differences',[(k,want['result'].get(k),got.get('result',{}).get(k)) for k in want['result'] if want['result'].get(k)!=got.get('result',{}).get(k)]);raise AssertionError(got.get('error'))
print('Matched',len(cases),'task and milestone claims')
c=copy.deepcopy(cases[12]);c['player']['task']['receivedPointMap']['daily']['30']=True
proc=subprocess.run([probe,str(root/'tables')],input=json.dumps(c)+'\n',text=True,capture_output=True,check=True);got=json.loads(proc.stdout);assert got['player']==c['player'] and 'error' in got,got
print('Repeat claim leaves player unchanged')
