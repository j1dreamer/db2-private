"""Independent visible Dreamland fragment pools, rotating on a server day."""
import copy,time
from functools import lru_cache
from .inventory import entity,entities
from .profile import table
from .state import integer
from .item_actions import description

EXTRA_TYPES=('fragment','fruitFragment','shipFragment','stone','fruit','starSign','evolutionItem','artifact','capsule','treasure','ship')
DEFAULT_SEEDS=('333x1','50670x10','102x500','341x3','120x2','20001x10','50680x10','325x1','119x2','21001x10','50320x10','60007x100')

def default_tile(position):return DEFAULT_SEEDS[(int(position)-1)%len(DEFAULT_SEEDS)]

@lru_cache(maxsize=1)
def defaults():
 heroes=sorted({r['kindId'] for r in table('soul') if r.get('star',0)>=3})
 artifacts=sorted(r['kindId'] for r in entities().values() if r.get('type')=='artifactFragment' and r.get('color',0)>=5)
 loot=lambda rows:[{'entityId':kind,'count':count,'extra':{}} for kind,count in rows]
 return {'enabled':True,'step':604800,'heroes':heroes,'artifacts':artifacts,
  'boxes':loot([(i,1) for i in (311,312,313,314,315,321,322,323,324,325,331,332,341,342,343,354,702,712,729,730)]),
  'tickets':loot([(101,100000),(102,500),(93,50),(119,2),(120,2),(91,2),(92,2),(61003,2),(94,2),(95,1),(113,2),(114,1),(117,1),(1,500),(2,200),(60007,100)]),
  'materials':loot([(20001,30),(20002,10),(20003,3),(21001,30),(21002,10),(21003,3),(23001,30),(23002,20)]),
  'extra':{typ:sorted(r['kindId'] for r in entities().values() if r.get('type')==typ) for typ in EXTRA_TYPES}}

def config(store):
 from . import liveops
 return {**copy.deepcopy(defaults()),**copy.deepcopy(liveops.configured(store,'dream').get('options',{}).get('rotation') or {})}

def validate(value):
 if not isinstance(value,dict) or type(value.get('enabled')) is not bool:raise ValueError('Trạng thái pool Dreamland không hợp lệ')
 result={'enabled':value['enabled'],'step':integer(value.get('step'),'Chu kỳ pool',3600,604800)}
 for key,typ in (('heroes','soul'),('artifacts','artifactFragment')):
  pool=value.get(key)
  if not isinstance(pool,list) or not 1<=len(pool)<=300 or any(type(i)is not int or entity(i)['type']!=typ for i in pool) or len(set(pool))!=len(pool):raise ValueError('Pool '+key+' cần các mảnh hợp lệ, không trùng')
  result[key]=list(pool)
 from .liveops import rewards
 for key,typ in (('boxes','box'),('tickets','money'),('materials','consumables')):
  pool=rewards(value.get(key,defaults()[key]))
  if any(entity(r['entityId'])['type']!=typ for r in pool) or len({r['entityId'] for r in pool})!=len(pool):raise ValueError('Pool '+key+' cần đúng loại vật phẩm, không trùng')
  result[key]=pool
 extra=value.get('extra',defaults()['extra'])
 if not isinstance(extra,dict) or any(k not in EXTRA_TYPES for k in extra):raise ValueError('Nhóm pool vật phẩm không hợp lệ')
 result['extra']={}
 for typ in EXTRA_TYPES:
  pool=extra.get(typ,defaults()['extra'][typ])
  if not isinstance(pool,list) or not 1<=len(pool)<=300 or any(type(i)is not int or entity(i)['type']!=typ for i in pool) or len(set(pool))!=len(pool):raise ValueError('Pool '+typ+' cần các vật phẩm hợp lệ, không trùng')
  result['extra'][typ]=list(pool)
 return result

def apply(store,player,now=None):
 from .liveops import desc
 cfg=config(store)
 if not cfg['enabled']:return
 rewards=player['activity']['dream']['activityItem']['rewardMap'];clock=int(time.time() if now is None else now)
 period=(clock+7*3600+3*86400)//cfg['step']
 for pos,value in rewards.items():
  if value=='event':continue
  rows=description(value);out=[]
  for index,row in enumerate(rows):
   kind=row['entityId'];typ=entity(kind)['type'];pool=cfg['heroes'] if typ=='soul' else cfg['artifacts'] if typ=='artifactFragment' or kind==333 else cfg['boxes'] if typ=='box' else cfg['tickets'] if typ=='money' else cfg['materials'] if typ=='consumables' else cfg['extra'].get(typ)
   if pool:
    selected=pool[(period+int(pos)+index)%len(pool)]
    row=copy.deepcopy(selected) if isinstance(selected,dict) else {**row,'entityId':selected,'count':20 if kind==333 else row['count']}
   out.append(row)
  rewards[pos]=desc(out)
