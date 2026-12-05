"""Account profile actions against reference; Python is test-only."""
import contextlib,copy,datetime,json,random,sqlite3,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,player_actions,local_boosts,online,mail
from server.profile import character
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;local=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7)));day=local.date().isoformat();y,w,_=local.date().isocalendar();week=f'{y}-{w}';rng=random.Random(317)
class Store:
 def __init__(self,p,cfg):
  self.p=copy.deepcopy(p);self.db=sqlite3.connect(':memory:');self.db.row_factory=sqlite3.Row;self.db.execute('CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER)');self.db.execute("INSERT INTO ops_records VALUES('activity:signIn',?,1,0)",(json.dumps(cfg),));self.db.commit()
 @contextlib.contextmanager
 def transaction(self):yield
 def player(self,account):return copy.deepcopy(self.p)
 def save(self,p):self.p=copy.deepcopy(p)
 def audit(self,*a):pass
role=character(100101,1);p={'id':1,'level':100,'privateDay':day,'privateTaskWeek':week,'actionPoint':160,'skillPoint':10,'timesMaxMap':{'actionPoint':160,'skillPoint':10},'nextRecoverTimeMap':{'actionPoint':0,'skillPoint':0},'coin':1000000,'gem':100000,'costGem':0,'vip':{'level':16,'buyActionPointTimes':0,'buySkillPointTimes':0,'buyCoinTimes':0},'team':{'roles':{'1':role},'friendshipAttr':{},'titleAttr':{}},'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':902,'count':1}}},'frameIds':[801],'chatSkinIds':[0,1],'titleInfoMap':{'401':{'imgId':401,'expireTime':0}},'photoInfo':{},'signInDays':0,'privateLocalBoosts':{str(i):{'day':day,'expires':now+60000} for i in (2,7,8)}}
cases=[]
for action,values in [('setPhotoImg',(1001,1002)),('setShipImg',(900,902,999)),('setTitleImg',(0,401,402)),('setChatSkin',(0,1,2))]:
 for image in values:cases.append({'player':copy.deepcopy(p),'action':action,'args':{'imgId':image},'config':{},'now':now,'draw':0})
for b in (True,False):cases.append({'player':copy.deepcopy(p),'action':'setHideEqpt','args':{'isHideEqpt':b},'config':{},'now':now,'draw':0})
for action in ('buyActionPoint','buySkillPoint','buyCoin','signIn'):
 for n in range(30):
  q=copy.deepcopy(p);q['level']=rng.randint(1,100);q['vip']['level']=rng.randint(0,16);q['vip']['buyActionPointTimes']=rng.randint(0,4);q['vip']['buySkillPointTimes']=rng.randint(0,20);q['vip']['buyCoinTimes']=rng.randint(0,20);q['signInDays']=rng.randint(0,7);config={'enabled':n%4!=0}
  cases.append({'player':q,'action':action,'args':{'isAd':rng.choice([True,False])},'config':config,'now':now,'draw':rng.choice([0,1000,1001,11000,11001,61000,61001,211000,211001,999999])})
for kind in range(1,9):
 for variant in range(5):
  q=copy.deepcopy(p);q['privateLocalBoosts']={};q['adViewTimeMap']={}
  if variant==1:q['privateLocalBoosts'][str(kind)]={'day':day,'expires':now+1000}
  if variant==2:q['adViewTimeMap'][str(kind)]=[now-1000]
  if variant==3:q['adViewTimeMap'][str(kind)]=[now-90000000]
  if variant==4:q['adViewTimeMap'][str(kind)]=[now-1000]*5
  cases.append({'player':q,'action':'viewAd','args':{'type':kind},'config':{},'now':now,'draw':0})
for variant in range(4):
 q=copy.deepcopy(p);q['privateLocalBoosts']={}
 if variant==1:q['privateLocalBoosts']['4']={'day':day,'expires':now+1000}
 if variant==2:q['privateLocalBoosts']['4']={'day':day,'expires':now-1}
 if variant==3:q['privateLocalBoosts']['4']={'day':'2000-01-01','expires':now+1000}
 cases.append({'player':q,'action':'adReward','args':{},'config':{},'now':now,'draw':0})
for seconds in (0,1,10,60,61,True):
 for elapsed in (0,9750,10000,120000):
  q=copy.deepcopy(p);q['privateOnlineClock']=now-elapsed;q['privateOnlineSeconds']=5;q['activity']={'map':{'online_reward':{'reachMap':{'onlineSeconds':9},'rewards':[{'status':1,'needMap':{'onlineSeconds':10}},{'status':1,'needMap':{'onlineSeconds':100}}]}}}
  cases.append({'player':q,'action':'incOnlineTime','args':{'seconds':seconds},'config':{},'now':now,'draw':0})
for action in ('read','receive','receiveAll','removeAllRead'):
 for mid in ('a','b','c','missing'):
  for system in (None,True,False):
   q=copy.deepcopy(p);q['extra']={'mails':[{'_id':'a','status':1,'isSys':True,'dropList':[{'entityId':101,'count':5,'extra':{}}]},{'_id':'b','status':1,'isSys':False,'dropList':[]},{'_id':'c','status':2,'isSys':True,'dropList':[]}]}
   args={'mailId':mid}
   if system is not None:args['isSys']=system
   cases.append({'player':q,'action':action,'args':args,'config':{},'now':now,'draw':0})
local_boosts.time.time=lambda:now/1000
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 inventory.secrets.randbelow=lambda n:min(c['draw'],n-1);st=Store(c['player'],c['config']);got=json.loads(line)
 try:
  route=('logic.mailHandler.' if c['action'] in ('read','receive','receiveAll','removeAllRead') else 'logic.pointHandler.' if c['action']=='adReward' else 'logic.playerHandler.')+c['action'];result=(mail if c['action'] in ('read','receive','receiveAll','removeAllRead') else local_boosts if c['action'] in ('viewAd','adReward') else online if c['action']=='incOnlineTime' else player_actions).handle(st,1,route,c['args']);out={k:v for k,v in result['_temp'].items() if k!='route'};want={'player':st.p,'result':out};assert got==want,(c,got,want)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'profile, purchase and sign-in cases')
