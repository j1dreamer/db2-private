"""Compare start-of-stage snapshots, retry reuse and validations."""
import contextlib,copy,datetime,json,sqlite3,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,combat_prefetch,gameplay,inventory
from server.profile import character
now=int(time.time()*1000);local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));day=local.date().isoformat();y,w,_=local.isocalendar();inventory.time.time=lambda:now/1000
combat_prefetch.begin=lambda *a:None
class Store:
 def __init__(self,p,prior=None):
  self.p=copy.deepcopy(p);self.events=[];self.db=sqlite3.connect(':memory:');self.db.row_factory=sqlite3.Row;self.db.execute('CREATE TABLE adventure_runs(player INTEGER PRIMARY KEY,data TEXT,expires INTEGER)')
  if prior:self.db.execute('INSERT INTO adventure_runs VALUES(1,?,?)',(json.dumps(prior['data']),prior['expires']))
  self.db.commit()
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):self.events.append(a)
base={'id':1,'level':100,'privateDay':day,'privateTaskWeek':f'{y}-{w}','actionPoint':100,'skillPoint':10,'timesMaxMap':{'actionPoint':160,'skillPoint':10},'nextRecoverTimeMap':{'actionPoint':0,'skillPoint':0},'vip':{'level':16},'smapStarMap':{'1':{'101':{'10101':3,'10102':3,'10103':3}}},'smapTimesMap':{},'bag':{'lastIdx':0,'items':{}},'team':{'roles':{'1':character(100101,1)}}}
cases=[]
for sid in (10101,10102,10103,10104,999999):
 for team in ([1],[1,1],[],[99]):
  for used in (0,10):
   p=copy.deepcopy(base);p['smapTimesMap']={'1':{'101':{str(sid):used}}};cases.append({'player':p,'args':{'smapId':sid,'teamIndexs':team},'now':now,'draw':1,'prior':None})
# Build a real saved run, then compare repeat, replacement and expired runs.
gameplay.secrets.randbelow=lambda n:1%n;adventure.secrets.choice=lambda a:a[1%len(a)]
st=Store(base);adventure.begin(st,1,{'smapId':10102,'teamIndexs':[1]});run=json.loads(st.db.execute('SELECT data FROM adventure_runs').fetchone()[0]);saved=st.p
for sid,expires in ((10102,now//1000+600),(10104,now//1000+600),(10102,now//1000-1)):
 cases.append({'player':copy.deepcopy(saved),'args':{'smapId':sid,'teamIndexs':[1]},'now':now,'draw':1,'prior':{'data':run,'expires':expires}})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 st=Store(c['player'],c['prior']);got=json.loads(line)
 try:
  response=adventure.begin(st,1,c['args']);run=json.loads(st.db.execute('SELECT data FROM adventure_runs').fetchone()[0]);reuse=not st.events
  want={'player':st.p,'result':{'run':run,'reuse':reuse,'abandoned':any(x[0]=='abandon_smap' for x in st.events),'temp':{k:v for k,v in response['_temp'].items() if k!='route'}}}
 except ValueError:want={'error':True,'player':c['player']}
 if got!=want:raise AssertionError((c['args'],c['prior'] is not None,got,want))
print('Matched',len(cases),'adventure begin cases')
