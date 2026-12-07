"""Timed rotation of an additional selectable advanced-summon wish hero."""
import time
from . import liveops
from .state import integer
KEY='summon-wish-rotation'
def config(store):return liveops.record(store,KEY,{'enabled':False,'start':0,'end':0,'step':86400,'classes':[]})
def validate(store,body):
 from . import summon_wish
 if type(body.get('enabled')) is not bool:raise ValueError('Trạng thái không hợp lệ')
 base=summon_wish.config(store);available=summon_wish.role_map();classes=body.get('classes')
 if not isinstance(classes,list) or not 1<=len(classes)<=100 or any(type(x)is not int or x not in available for x in classes) or len(set(classes))!=len(classes):raise ValueError('Chọn các tướng khác nhau có trong danh mục')
 if not base['classes']:raise ValueError('Hãy chọn ít nhất một tướng Cầu Nguyện cố định trước')
 start=integer(body.get('start'),'Bắt đầu',0,4102444800);end=integer(body.get('end'),'Kết thúc',0,4102444800);step=integer(body.get('step'),'Thời lượng mỗi tướng',60,31536000)
 if end<=start:raise ValueError('Kết thúc phải sau bắt đầu')
 return {'enabled':body['enabled'],'start':start,'end':end,'step':step,'classes':classes}
def state(store,now=None):
 cfg=config(store);now=int(time.time() if now is None else now);active=bool(cfg['enabled'] and cfg['start']<=now<cfg['end'] and cfg['classes']);i=((now-cfg['start'])//cfg['step'])%len(cfg['classes']) if active else None
 next_at=(cfg['end'] if len(cfg['classes'])==1 else min(cfg['end'],cfg['start']+((now-cfg['start'])//cfg['step']+1)*cfg['step'])) if active else cfg['start'] if cfg['enabled'] and now<cfg['start'] else None
 return {'active':active,'index':i,'current':cfg['classes'][i] if active else None,'nextAt':next_at}
def effective(store,player=None):
 from . import summon_wish
 from .gacha_rotation import sss_classes
 allowed=sss_classes();base=summon_wish.config(store);base['classes']=[c for c in base['classes'] if c in allowed];state_=state(store)
 # Keep every scheduled rotation hero eligible for the prayer guarantee,
 # including upcoming candidates before they become the active slot.
 rotation=config(store)
 role_to_class={role:cls for cls,role in summon_wish.role_map().items()}
 rotating_classes=[*rotation.get('classes',[])]
 if player is not None:
  from .gameplay import pool_role_ids
  from .gacha_rotation import entries
  pool=(202,203,204)[player['point']['selectAdvancedIdx']]
  # Include the pool's rotating candidates as protection targets as well as
  # whichever hero is currently occupying the first slot.
  from .gacha_rotation import config as pool_rotation_config
  pool_rotation=pool_rotation_config(store,pool)
  rotating_classes.extend(role_to_class[kind] for kind in
   [r.get('entityId') for r in pool_rotation.get('candidates',[])]
   if kind in role_to_class)
  rotating_classes.extend(role_to_class[role] for role in pool_role_ids(pool,entries(store,pool))
   if role in role_to_class)
 for cls in rotating_classes:
  if cls in allowed and cls not in base['classes']:base['classes'].append(cls)
 return base
