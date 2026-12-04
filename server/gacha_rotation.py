"""Scheduled replacement of one weighted row in a custom summon pool."""
import copy,json,time
from . import liveops
from .inventory import entity
from .state import integer
POOLS=(102,202,203,204)
def config(store,pool):return liveops.record(store,'gacha-rotation:'+str(pool),{'enabled':False,'slot':0,'start':0,'end':0,'step':86400,'candidates':[]})
def base_entries(store,pool):
 return [json.loads(r[0]) for r in store.db.execute('SELECT data FROM pool_entries WHERE pool=? ORDER BY entity',(pool,))] if store else []
def validate(store,body):
 pool=integer(body.get('pool'),'Pool',1)
 if pool not in POOLS or type(body.get('enabled'))is not bool:raise ValueError('Pool hoặc trạng thái không hợp lệ')
 slot=integer(body.get('slot'),'Ô xoay',1);start=integer(body.get('start'),'Bắt đầu',0,4102444800);end=integer(body.get('end'),'Kết thúc',0,4102444800);step=integer(body.get('step'),'Thời gian mỗi tướng',60,31536000)
 if end<=start:raise ValueError('Kết thúc phải sau bắt đầu')
 entries=base_entries(store,pool);selected=next((r for r in entries if r['entityId']==slot),None)
 if not selected or entity(slot)['type']!='role':raise ValueError('Ô xoay phải là tướng trong pool tùy chỉnh')
 candidates=liveops.rewards(body.get('candidates',[]));ids=[r['entityId'] for r in candidates]
 if len(set(ids))!=len(ids) or any(entity(i)['type']!='role' for i in ids):raise ValueError('Danh sách xoay cần các tướng khác nhau')
 others={r['entityId'] for r in entries if r['entityId']!=slot}
 if others.intersection(ids):raise ValueError('Tướng xoay đã có trong ô cố định khác của pool')
 return pool,{'enabled':body['enabled'],'slot':slot,'start':start,'end':end,'step':step,'candidates':candidates}
def state(store,pool,now=None):
 cfg=config(store,pool);now=int(time.time() if now is None else now);active=bool(cfg['enabled'] and cfg['start']<=now<cfg['end'] and cfg['candidates'])
 index=((now-cfg['start'])//cfg['step'])%len(cfg['candidates']) if active else None
 return {'active':active,'index':index,'current':cfg['candidates'][index] if active else None,'nextAt':(cfg['end'] if len(cfg['candidates'])==1 else min(cfg['end'],cfg['start']+((now-cfg['start'])//cfg['step']+1)*cfg['step'])) if active else cfg['start'] if cfg['enabled'] and now<cfg['start'] else None}
def entries(store,pool,now=None):
 rows=base_entries(store,pool);cfg=config(store,pool);current=state(store,pool,now)['current']
 if current:
  for i,row in enumerate(rows):
   if row['entityId']==cfg['slot']:
    rows[i]={**copy.deepcopy(current),'weight':row['weight']};break
 return rows
