"""Verify post-replay reward application using a mocked trusted engine result."""
import asyncio,contextlib,copy,datetime,json,sqlite3,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,combat_prefetch,gameplay,inventory
from server.profile import character
now=int(time.time()*1000);local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));day=local.date().isoformat();y,w,_=local.isocalendar();inventory.time.time=lambda:now/1000
combat_prefetch.begin=lambda *a:None;combat_prefetch.finish=lambda *a:None
proof=None
async def outcome(*a):return proof,False
combat_prefetch.outcome=outcome
class Store:
 def __init__(self,p,run=None,expires=None):
  self.p=copy.deepcopy(p);self.db=sqlite3.connect(':memory:');self.db.row_factory=sqlite3.Row;self.db.execute('CREATE TABLE adventure_runs(player INTEGER PRIMARY KEY,data TEXT,expires INTEGER)')
  if run:self.db.execute('INSERT INTO adventure_runs VALUES(1,?,?)',(json.dumps(run),expires))
  self.db.commit()
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):pass
base={'id':1,'level':100,'privateDay':day,'privateTaskWeek':f'{y}-{w}','actionPoint':100,'skillPoint':10,'timesMaxMap':{'actionPoint':160,'skillPoint':10},'nextRecoverTimeMap':{'actionPoint':0,'skillPoint':0},'vip':{'level':16},'smapStarMap':{'1':{'101':{'10101':3}}},'smapTimesMap':{},'bag':{'lastIdx':0,'items':{}},'team':{'roles':{'1':character(100101,1)},'friendshipAttr':{},'titleAttr':{}},'coin':0,'gem':0,'experience':0,'nextLevelExp':1,'guildSkill':{'attr':{}},'power':0}
gameplay.secrets.randbelow=lambda n:1%n;adventure.secrets.choice=lambda a:a[1%len(a)];cases=[]
for level in (20,80,100):
 for exp in (0,999):
  p=copy.deepcopy(base);p['level']=level;p['team']['roles']['1']['experience']=exp
  st=Store(p);adventure.begin(st,1,{'smapId':10102,'teamIndexs':[1]});run=json.loads(st.db.execute('SELECT data FROM adventure_runs').fetchone()[0]);p=st.p
  for star in (1,2,3):
   for outcome_kind in ('valid','wrong_star','wrong_tick','loss'):
    result={'isWin':outcome_kind!='loss','star':star if outcome_kind!='wrong_star' else (star%3)+1,'tickNumber':21 if outcome_kind=='wrong_tick' else 20}
    cases.append({'player':p,'run':run,'args':{'star':star,'teamIndexs':[1],'seed':run['seed'],'tickNumber':20},'expires':now//1000+600,'now':now,'proof':result})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 proof=c['proof'];st=Store(c['player'],c['run'],c['expires']);got=json.loads(line)
 try:
  out=asyncio.run(adventure.end(st,1,c['args']));want={'player':st.p,'result':{k:v for k,v in out['_temp'].items() if k!='route'}}
 except ValueError:want={'error':True,'player':c['player']}
 if got!=want:raise AssertionError((c['args'],proof,got,want))
print('Matched',len(cases),'mock-verified adventure victory cases')
