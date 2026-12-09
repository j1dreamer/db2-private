"""Dreamland rewards linked to the previous SP banner and treasure chests."""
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
 return {'enabled':True,'step':604800,'heroSource':'previous_banner','heroes':heroes,'artifacts':artifacts,'artifactBoxes':[331,333],
  'boxes':loot([(i,1) for i in (311,312,313,314,315,321,322,323,324,325,331,332,341,342,343,354,702,712,729,730)]),
  'tickets':loot([(101,100000),(102,500),(93,50),(119,2),(120,2),(91,2),(92,2),(61003,2),(94,2),(95,1),(113,2),(114,1),(117,1),(1,500),(2,200),(60007,100)]),
  'materials':loot([(20001,30),(20002,10),(20003,3),(21001,30),(21002,10),(21003,3),(23001,30),(23002,20)]),
  'extra':{typ:sorted(r['kindId'] for r in entities().values() if r.get('type')==typ) for typ in EXTRA_TYPES}}

def config(store):
 from . import liveops
 return {**copy.deepcopy(defaults()),**copy.deepcopy(liveops.configured(store,'dream').get('options',{}).get('rotation') or {})}

def validate(value):
 if not isinstance(value,dict) or type(value.get('enabled')) is not bool:raise ValueError('Trạng thái pool Dreamland không hợp lệ')
 result={'enabled':value['enabled'],'step':integer(value.get('step'),'Chu kỳ pool',3600,2592000)}
 source=value.get('heroSource','previous_banner')
 if source not in ('previous_banner','manual'):raise ValueError('Nguồn mảnh tướng Dreamland không hợp lệ')
 result['heroSource']=source
 for key,typ in (('heroes','soul'),('artifacts','artifactFragment')):
  pool=value.get(key)
  if not isinstance(pool,list) or not 1<=len(pool)<=300 or any(type(i)is not int or entity(i)['type']!=typ for i in pool) or len(set(pool))!=len(pool):raise ValueError('Pool '+key+' cần các mảnh hợp lệ, không trùng')
  result[key]=list(pool)
 boxes=value.get('artifactBoxes',defaults()['artifactBoxes'])
 if not isinstance(boxes,list) or len(boxes)!=2 or boxes[0] not in (331,332) or boxes[1] not in (332,333) or any(type(i)is not int for i in boxes) or boxes[0]==boxes[1]:raise ValueError('Chọn rương thường/hiếm ở pool A và rương hiếm/quý ở pool B')
 result['artifactBoxes']=list(boxes)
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

def previous_banner(store,now=None):
 """Describe the most recent completed SP banner before the current banner."""
 from .sp_events import config as banner_config
 from .inventory import entity
 clock=time.time() if now is None else now
 banners=[b for b in banner_config(store)['banners'] if b.get('enabled')]
 active=[b for b in banners if b['start']<=clock<b['end']]
 if active:anchor=max(active,key=lambda b:(b['start'],b['id']))['start']
 else:
  started=[b for b in banners if b['start']<=clock]
  anchor=max(started,key=lambda b:(b['start'],b['id']))['start'] if started else None
 if anchor is None:return None
 previous=[b for b in banners if b['end']<=anchor]
 if not previous:return None
 banner=max(previous,key=lambda b:(b['end'],b['start'],b['id']))
 role=entity(banner['roleId']);soul=next((r for r in table('soul') if r['classId']==role.get('classId')),None)
 if soul is None:return None
 return {'id':banner['id'],'name':banner['name'],'roleId':banner['roleId'],'soulId':soul['kindId']}

def artifact_fragments(box_id):
 """Read the shard pool from the actual ENG chest definition."""
 chest=entity(box_id);raw=chest.get('extra',{}).get('rdDropListDesc') or chest.get('extra',{}).get('dropListDesc') or ''
 from .item_actions import description
 out=[]
 for part in raw.split(','):
  token=part.rsplit('_W',1)[0]
  for reward in description(token):
   if entity(reward['entityId'])['type']=='artifactFragment' and reward['entityId'] not in {r['entityId'] for r in out}:out.append(reward)
 if not out:raise ValueError('Rương bảo vật không có pool mảnh hợp lệ')
 return out

def hero_pool(store,cfg,now=None):
 if cfg.get('heroSource','previous_banner')=='previous_banner':
  previous=previous_banner(store,now)
  if previous:return [previous['soulId']]
  return []
 return cfg['heroes']

def apply(store,player,now=None):
 from . import liveops
 cfg=config(store)
 if not cfg['enabled']:return
 rewards=player['activity']['dream']['activityItem']['rewardMap'];clock=int(time.time() if now is None else now)
 schedule=liveops.configured(store,'dream')
 period=max(0,(clock-int(schedule['start']))//cfg['step']) if 'start' in schedule else (clock+7*3600+3*86400)//cfg['step']
 heroes=hero_pool(store,cfg,clock);artifact_box=cfg.get('artifactBoxes',[331,333])[period%2];artifacts=artifact_fragments(artifact_box)
 for pos,value in rewards.items():
  if value=='event':continue
  rows=description(value);out=[]
  for index,row in enumerate(rows):
   # The screenshots define a fixed reward for each board position.  Only the
   # two rotating shard families are allowed to change identity; rotating the
   # other item types by category moved chests, currencies and materials into
   # the wrong spaces.  In particular, a treasure chest (e.g. #333) is a board
   # reward, not an artifact-fragment slot.
   typ=entity(row['entityId'])['type']
   pool=heroes if typ=='soul' else artifacts if typ=='artifactFragment' else None
   if pool:
    selected=pool[(period+int(pos)+index)%len(pool)]
    row=copy.deepcopy(selected) if isinstance(selected,dict) else {**row,'entityId':selected,'count':row['count']}
   out.append(row)
  rewards[pos]=liveops.desc(out)
