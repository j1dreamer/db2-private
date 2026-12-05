"""Compare star chests and special-map purchases to existing backend."""
import contextlib,copy,json,sqlite3,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure,inventory,local_boosts
from server.profile import table
now=1700000000000;inventory.time.time=lambda:now/1000
class Store:
 def __init__(self,p,settings):
  self.p=copy.deepcopy(p);self.db=sqlite3.connect(':memory:');self.db.execute('CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER)');self.db.execute("INSERT INTO ops_records VALUES('economy:rewards',?,1,0)",(json.dumps(settings),));self.db.commit()
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,_):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):pass
base={'id':1,'level':100,'gem':10000,'coin':0,'costGem':0,'vip':{'level':16,'buyMapType5Times':0},'smapStarMap':{},'bmapBoxReceivedMap':{},'bag':{'lastIdx':0,'items':{}},'team':{'roles':{}}}
cases=[]
for level in (1,79,80,100):
 for vip in (0,16):
  for count in (0,1,9,10,14,15):
   for gem in (0,100000):
    p=copy.deepcopy(base);p['level']=level;p['gem']=gem;p['vip']={'level':vip,'buyMapType5Times':count};cases.append({'player':p,'action':'buyMapType5Times','args':{},'settings':{},'now':now})
for bid in (101,102,201,9999):
 maps=[r for r in table('smap') if r['bmapId']==bid and r['repeatable']];typ=1 if bid<200 else 2
 for stars in (0,1,2,3):
  for threshold in (7,14,21,22):
   for claimed in (False,True):
    p=copy.deepcopy(base);p['smapStarMap']={str(typ):{str(bid):{str(r['kindId']):stars for r in maps}}};p['bmapBoxReceivedMap']={str(bid):{str(threshold):True}} if claimed else {}
    settings={'stars14':[{'entityId':1,'count':3,'extra':{}},{'entityId':121,'count':2,'extra':{}}],'stars21':[]}
    cases.append({'player':p,'action':'receiveBmapAward','args':{'bmapId':bid,'star':threshold},'settings':settings,'now':now})
for level in (10,100):
 for vip in (0,16):
  for current in (0,10,100):
   for times in (0,1,99):
    for local in (False,True):
     p=copy.deepcopy(base);p['level']=level;p['vip']={'level':vip,'resetSmapTimesTimesMap':{'1':{'101':{'10102':times}}}};p['privateDay']='2023-11-15';p['privateLocalBoosts']={'1':{'day':'2023-11-15','expires':now+10000}};p['smapStarMap']={'1':{'101':{'10101':3}}};p['smapTimesMap']={'1':{'101':{'10102':current}}}
     cases.append({'player':p,'action':'resetSmapTimes','args':{'smapId':10102,'isAd':local},'settings':{},'now':now})
local_boosts.time.time=lambda:now/1000
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 st=Store(c['player'],c['settings']);got=json.loads(line)
 try:
  result=adventure.receive_box(st,1,c['args']) if c['action']=='receiveBmapAward' else adventure.reset(st,1,c['args']) if c['action']=='resetSmapTimes' else adventure.buy_type5(st,1,c['args']);want={'player':st.p,'result':{k:v for k,v in result['_temp'].items() if k!='route'}}
 except ValueError:want={'error':True,'player':c['player']}
 if got!=want:raise AssertionError((c,got,want))
print('Matched',len(cases),'chapter chest and special-map purchase cases')
