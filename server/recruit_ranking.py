"""Server-local recruitment rankings with durable, idempotent period settlement."""
import copy,json,secrets,time
from . import liveops
from .state import integer
NAMES=('scorePoint1','scorePoint2','scorePoint3')

def validate(rows):
 if not isinstance(rows,list) or len(rows)>20:raise ValueError('Tối đa 20 khoảng hạng')
 result=[];last=0
 for row in rows:
  first=integer(row.get('rankBegin'),'Hạng đầu',1,10000);end=integer(row.get('rankEnd'),'Hạng cuối',first,10000)
  if first<=last:raise ValueError('Khoảng hạng phải tăng và không trùng')
  last=end;reward=liveops.rewards(row.get('rewards',[]))
  if len(reward)>3:raise ValueError('Client chỉ hiển thị tối đa 3 phần thưởng mỗi hạng')
  result.append({'rankBegin':first,'rankEnd':end,'limit':integer(row.get('limit',0),'Điểm tối thiểu',0,10**9),'rewards':reward})
 return result

def interval(store,name,ws,we):
 cfg=liveops.configured(store,name)
 if 'start' in cfg:
  w=liveops.window(cfg);return str(w['start']),int(w['end']),w['active']
 return str(ws//1000),we//1000,liveops.is_open(store,name)

def prepare(store,p,name,weekly,ws,we):
 period,end,active=interval(store,name,ws,we);all_progress=p['privateActivities'].setdefault('recruitProgress',{});old=all_progress.get(name)
 if old is None:
  old={'period':period,'score':weekly['score'].get(name,0),'boxes':weekly['boxes'].get(name,{})};all_progress[name]=old
 elif old.get('period')!=period and active:
  old={'period':period,'score':0,'boxes':{}};all_progress[name]=old
 elif name in weekly['score']:
  old['score']=weekly['score'][name];old['boxes']=copy.deepcopy(weekly['boxes'].get(name,{}))
 if old.get('score',0):weekly['score'][name]=old['score']
 else:weekly['score'].pop(name,None)
 if old.get('boxes'):weekly['boxes'][name]=copy.deepcopy(old['boxes'])
 else:weekly['boxes'].pop(name,None)
 return period,end

def record(store,p,name,weekly,ws,we):
 period,end,_=interval(store,name,ws,we);score=weekly['score'].get(name,0);p['privateActivities']['recruitProgress'][name]={'period':period,'score':score,'boxes':copy.deepcopy(weekly['boxes'].get(name,{}))}
 if score<=0:return
 from .recruit_reference import ranking as reference_ranking
 ranking=liveops.configured(store,name).get('options',{}).get('ranking',reference_ranking(name))
 store.db.execute('INSERT INTO recruit_periods(name,period,end,ranking) VALUES(?,?,?,?) ON CONFLICT(name,period) DO UPDATE SET end=excluded.end,ranking=excluded.ranking WHERE settled=0',(name,period,end,json.dumps(ranking,ensure_ascii=False)))
 store.db.execute('INSERT INTO recruit_scores VALUES(?,?,?,?) ON CONFLICT(name,period,player) DO UPDATE SET score=excluded.score',(name,period,p['id'],score))

def backfill(store):
 """Migrate existing current-period scores once, including offline players."""
 key='recruit-ranking-migration-v1'
 if liveops.record(store,key):return
 from .activities import periods
 with store.transaction():
  if liveops.record(store,key):return
  _,_,_,_,ws,we=periods();count=0
  for row in store.db.execute('SELECT account FROM players').fetchall():
   p=store.player(row['account'])
   if not p or p.get('isBan'):continue
   weekly=p['privateActivities']['weekly']
   for name in NAMES:
    if weekly['score'].get(name,0)>0 and interval(store,name,ws,we)[2]:
     record(store,p,name,weekly,ws,we);count+=1
   store.save(p)
  liveops.put(store,key,{'migrated':count,'at':int(time.time())})

def settle(store):
 now=int(time.time())
 for row in store.db.execute('SELECT * FROM recruit_periods WHERE settled=0 AND end<=?',(now,)).fetchall():
  with store.transaction():
   current=store.db.execute('SELECT * FROM recruit_periods WHERE name=? AND period=? AND settled=0',(row['name'],row['period'])).fetchone()
   if not current:continue
   ranking=json.loads(current['ranking']);people=[]
   for entry in store.db.execute('SELECT s.score,p.data FROM recruit_scores s JOIN players p ON p.id=s.player WHERE s.name=? AND s.period=? ORDER BY s.score DESC,s.player',(row['name'],row['period'])):
    p=json.loads(entry['data'])
    if not p.get('isBan'):people.append((p,entry['score']))
   awards=[]
   for rank,(p,score) in enumerate(people,1):
    rule=next((x for x in ranking if x['rankBegin']<=rank<=x['rankEnd'] and score>=x['limit']),None)
    if rule:
     if len(p['extra']['mails'])>=200:break
     awards.append((p,score,rank,rule['rewards']))
   else:
    for p,score,rank,loot in awards:
     mail={'_id':secrets.token_hex(12),'senderId':0,'senderName':'Hệ thống','title':'Chiêu mộ · BXH #'+str(rank),'body':'Điểm: '+str(score)+' · Kết toán server riêng','status':1,'isSys':True,'dropList':copy.deepcopy(loot),'ctime':now*1000}
     p['extra']['mails'].append(mail);store.save(p);store.notify(p['userId'],'onNewMail',{'mail':mail})
    store.db.execute('UPDATE recruit_periods SET settled=1 WHERE name=? AND period=?',(row['name'],row['period']))
    store.audit('recruit_settlement',{'name':row['name'],'period':row['period'],'participants':len(people),'mails':len(awards)})
