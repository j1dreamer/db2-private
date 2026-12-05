"""Compare finish validation and replay payload against current backend."""
import asyncio,contextlib,copy,datetime,json,sqlite3,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,combat_prefetch,gameplay,inventory
from server.profile import character
now=int(time.time()*1000);local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));day=local.date().isoformat();y,w,_=local.isocalendar();inventory.time.time=lambda:now/1000
combat_prefetch.begin=lambda *a:None;combat_prefetch.finish=lambda *a:None
captured=[]
async def outcome(store,pid,run,payload):captured.append(payload);return ({'isWin':True,'star':1,'tickNumber':20},False)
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
gameplay.secrets.randbelow=lambda n:1%n;adventure.secrets.choice=lambda a:a[1%len(a)];st=Store(base);adventure.begin(st,1,{'smapId':10102,'teamIndexs':[1]});run=json.loads(st.db.execute('SELECT data FROM adventure_runs').fetchone()[0]);p=st.p
args={'star':1,'teamIndexs':[1],'seed':run['seed'],'tickNumber':20,'manualRecordMap1':{'1':[{'teamId':1,'skillId':100}]},'manualRecordMap2':{}}
cases=[]
for change in ({},{'seed':0},{'seed':run['seed']+1},{'tickNumber':10001},{'teamIndexs':[9]},{'teamIndexs':[]},{'manualRecordMap1':{'0':[]}},{'manualRecordMap2':{'1':[{'teamId':3,'skillId':1}]}},{'shipIdxs':[5]},{'star':4}):
 a={**args,**change};cases.append({'player':p,'run':run,'args':a,'expires':now//1000+600,'now':now})
cases.append({'player':p,'run':run,'args':args,'expires':now//1000-1,'now':now})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 st=Store(c['player'],c['run'],c['expires']);captured.clear();got=json.loads(line)
 try:
  asyncio.run(adventure.end(st,1,c['args']));want={'result':{'star':c['args']['star'],'tickNumber':c['args']['tickNumber'],'payload':captured[0]}}
 except ValueError:want={'error':True}
 if got!=want:raise AssertionError((c['args'],got,want))
print('Matched',len(cases),'adventure finish validation cases')
