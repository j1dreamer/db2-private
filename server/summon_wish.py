"""Private advanced-summon wish policy. The original online odds are unavailable."""
import copy,json,secrets
from functools import lru_cache
from fractions import Fraction
from . import liveops
from .state import integer
KEY='summon-wish'

def role_map():
 from .gameplay import rows
 role_ids={r['kindId'] for r in rows('role')}
 return {s['classId']:s['roleId'] for s in rows('soul') if s['roleId'] in role_ids}

def config(store):
 return liveops.record(store,KEY,{'enabled':False,'maxLuck':80,'baseBps':100,'maxBps':200,'classes':[]})

def validate(data):
 if not isinstance(data,dict) or type(data.get('enabled')) is not bool:raise ValueError('Trạng thái Cầu Nguyện không hợp lệ')
 classes=data.get('classes');available=role_map()
 if not isinstance(classes,list) or len(classes)>200 or len(set(classes))!=len(classes) or any(type(i)is not int or i not in available for i in classes):raise ValueError('Danh sách tướng Cầu Nguyện không hợp lệ')
 if data['enabled'] and not classes:raise ValueError('Cần chọn ít nhất một tướng Cầu Nguyện')
 base=integer(data.get('baseBps'),'Tỷ lệ ban đầu',0,10000);maximum=integer(data.get('maxBps'),'Tỷ lệ tối đa',base,10000)
 if base==0 and maximum>0:raise ValueError('Tỷ lệ ban đầu phải lớn hơn 0 khi tỷ lệ tối đa khác 0')
 return {'enabled':data['enabled'],'maxLuck':integer(data.get('maxLuck'),'Mốc bảo hiểm',1,1000),'baseBps':base,'maxBps':maximum,'classes':classes}

def refresh(store,player):
 from . import wish_rotation
 point=player['point'];before=copy.deepcopy(point);cfg=wish_rotation.effective(store,player);classes=cfg['classes']
 if not cfg['enabled'] or not classes:point['advancedSpecialInfo']=None
 else:
  if point.get('advancedLuckClassId') not in classes:
   point['advancedLuckClassId']=classes[0]
  point['advancedLuck']=max(0,min(int(point.get('advancedLuck',0)),cfg['maxLuck']-1))
  bonus=chance_bps(cfg,point['advancedLuck'])/10000
  rates={}
  from .gameplay import rows
  from .gacha_rotation import entries as current_pool_entries
  pool=(202,203,204)[point['selectAdvancedIdx']]
  pool_entries=current_pool_entries(store,pool)
  role_classes={r['kindId']:r['classId'] for r in rows('role')}
  for i in classes:
   ordinary=float(native_probability(store,player,i,pool_entries,role_classes));total=1.0 if point['advancedLuck']+1>=cfg['maxLuck'] else bonus+(1-bonus)*ordinary
   rates[str(i)]=total/2
  from . import gacha_rotation
  rotate=wish_rotation.state(store);pool=(202,203,204)[point['selectAdvancedIdx']];pool_rotate=gacha_rotation.state(store,pool)
  deadlines=[x for x in (rotate['nextAt'],pool_rotate['nextAt']) if x]
  point['advancedSpecialInfo']={'classIds':classes,'maxLuckMap':{str(i):cfg['maxLuck'] for i in classes},'baseRateMap':rates,'maxRateIncRatio':0,'endTime':min(deadlines)*1000 if deadlines else 4102444800000}
 return before!=point

def chance_bps(cfg,luck):
 return cfg['baseBps']+(cfg['maxBps']-cfg['baseBps'])*min(luck,cfg['maxLuck'])//cfg['maxLuck']

def decide(cfg,luck):
 return luck+1>=cfg['maxLuck'] or secrets.randbelow(10000)<chance_bps(cfg,luck)

@lru_cache(maxsize=20000)
def drop_probability(drop,class_id):
 from .gameplay import rows
 classes={r['kindId']:r['classId'] for r in rows('role')}
 def visit(node,seen):
  if node in seen:raise ValueError('Chu kỳ bảng thưởng')
  groups={}
  for r in rows('drop'):
   if r['classId']==node and r['weight']>0:groups.setdefault(r['groupId'],[]).append(r)
  if not groups:raise ValueError('Không tìm thấy bảng thưởng')
  miss=Fraction(1)
  for group in groups.values():
   total=sum(r['weight'] for r in group);prob=Fraction(0)
   for r in group:
    chance=visit(r['refClassId'],seen|{node}) if r['refClassId'] else Fraction(int(classes.get(r['entityId'])==class_id))
    prob+=Fraction(r['weight'],total)*chance
   miss*=1-prob
  return 1-miss
 return visit(drop,set())

def native_probability(store,player,class_id,overrides=None,classes=None):
 """Probability that the next ordinary advanced draw includes the class."""
 from .gameplay import rows
 from .rules import constants
 index=player['point']['selectAdvancedIdx'];pool=(202,203,204)[index]
 if classes is None:classes={r['kindId']:r['classId'] for r in rows('role')}
 if overrides is None:
  from .gacha_rotation import entries as current_pool_entries
  overrides=current_pool_entries(store,pool)
 if overrides:
  total=sum(r['weight'] for r in overrides)
  return Fraction(sum(r['weight'] for r in overrides if classes.get(r['entityId'])==class_id),total)
 previous=player['point']['advancedTimes'];limit=constants('server.POINT.CONSTS.ADVANCED_MUST_STAR3_TIMES')
 if (previous+1)%limit==0:
  pool=next(r['refClassId'] for r in rows('drop') if r['classId']==pool and r['refClassId'] and any(x['classId']==r['refClassId'] and isinstance(x['extra'],dict) and x['extra'].get('star',0)>=3 for x in rows('drop')))
 elif previous==0:pool=201
 return drop_probability(pool,class_id)
