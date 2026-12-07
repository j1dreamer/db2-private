"""Scheduled replacement of one weighted hero row in a custom summon pool."""
import copy,json,time
from functools import lru_cache
from . import liveops
from .inventory import entity
from .state import integer
POOLS=(102,202,203,204)
@lru_cache(maxsize=1)
def sss_classes():
 from .profile import table
 return {r['classId'] for r in table('soul') if r.get('star',0)>=3}
def eligible(kind):
 return entity(kind)['type']=='role'
def default_advanced(pool):
 from .profile import table
 drops=table('drop');root=[r for r in drops if r['classId']==pool]
 high=next(r for r in root if r['refClassId'] and any(x['classId']==r['refClassId'] and isinstance(x['extra'],dict) and x['extra'].get('star',0)>=3 for x in drops))
 heroes=[r for r in drops if r['classId']==high['refClassId'] and r['entityId'] and eligible(r['entityId']) and r['weight']>0]
 if not heroes:raise ValueError('Pool cao cấp không có tướng SSS')
 total=sum(r['weight'] for r in heroes);result=[]
 for r in root:
  if not r['refClassId'] and r['entityId'] and eligible(r['entityId']):result.append({'entityId':r['entityId'],'count':r['count'] or 1,'extra':r['extra'] if isinstance(r['extra'],dict) else {},'weight':r['weight']*total})
 for r in heroes:result.append({'entityId':r['entityId'],'count':r['count'] or high['count'] or 1,'extra':r['extra'] if isinstance(r['extra'],dict) else {},'weight':high['weight']*r['weight']})
 # The in-game card exchange shows nine shared heroes followed by four pool
 # exclusives. Keep that exact hero roster available before an admin saves a
 # custom list, with the same featured-hero weight as the source entries.
 shared=(107504,104004,104104,104504,104604,104704,104804,104904,105004)
 by_id={r['entityId']:r for r in result};weight=result[0]['weight'] if result else 1
 for kind in shared:
  if kind not in by_id:by_id[kind]={'entityId':kind,'count':1,'extra':{'star':3},'weight':weight}
 order=list(dict.fromkeys((*shared,*(r['entityId'] for r in result))))
 return [by_id[kind] for kind in order]
def config(store,pool):return liveops.record(store,'gacha-rotation:'+str(pool),{'enabled':False,'slot':0,'start':0,'end':0,'step':86400,'candidates':[]})
def base_entries(store,pool):
 if not store:return []
 rows=[json.loads(r[0]) for r in store.db.execute('SELECT data FROM pool_entries WHERE pool=? ORDER BY entity',(pool,))]
 if pool in (202,203,204):rows=[r for r in rows if entity(r['entityId'])['type']=='role']
 if rows:
  config=liveops.record(store,'pool-revision:'+str(pool),{});order=config.get('heroes',[])
  if pool in (202,203,204) and not order:
   # Upgrade older manual pool edits in place conceptually: keep their
   # featured entries and add the nine shared card choices from the game UI.
   shared=(107504,104004,104104,104504,104604,104704,104804,104904,105004)
   current={r['entityId']:r for r in rows};defaults={r['entityId']:r for r in default_advanced(pool)}
   for kind in shared:
    if kind not in current:current[kind]=defaults[kind]
   rotation=liveops.record(store,'gacha-rotation:'+str(pool),{})
   order=[rotation['slot']]if rotation.get('enabled') and rotation.get('slot') in current else []
   order.extend(kind for kind in shared if kind in current and kind not in order)
   order.extend(r['entityId'] for r in rows if r['entityId'] not in order)
   rows=[current[kind] for kind in order]
  else:
   positions={kind:i for i,kind in enumerate(order)}
   rows.sort(key=lambda r:(positions.get(r['entityId'],len(positions)),r['entityId']))
 return rows
def validate(store,body):
 pool=integer(body.get('pool'),'Pool',1)
 if pool not in POOLS or type(body.get('enabled'))is not bool:raise ValueError('Pool hoặc trạng thái không hợp lệ')
 slot=integer(body.get('slot'),'Ô xoay',1);start=integer(body.get('start'),'Bắt đầu',0,4102444800);end=integer(body.get('end'),'Kết thúc',0,4102444800);step=integer(body.get('step'),'Thời gian mỗi tướng',60,31536000)
 if end<=start:raise ValueError('Kết thúc phải sau bắt đầu')
 entries=base_entries(store,pool);roles=[r for r in entries if eligible(r['entityId'])];selected=roles[0] if roles else None
 if selected and slot!=selected['entityId']:raise ValueError('Chỉ ô tướng đầu tiên được dùng làm ô xoay và bảo hiểm')
 selected=next((r for r in entries if r['entityId']==slot),None)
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
 if pool in (202,203,204):
  rows=[r for r in rows if eligible(r['entityId'])]
  if not rows:rows=default_advanced(pool)
 return rows
