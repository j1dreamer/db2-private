"""Private, named selection boxes over ENG's per-instance box format (#351)."""
from .profile import table
from .inventory import entity,insert
from .state import integer
from functools import lru_cache
import copy

def presets():
 from .sp_events import role_catalog
 classes={r['classId']for r in role_catalog()}
 souls=sorted((r for r in table('soul')if r['classId']in classes),key=lambda r:r['classId'])
 if {r['classId']for r in souls}!=classes or len(souls)!=len(classes):raise ValueError('Danh sách mảnh SP chưa đầy đủ')
 result={f'sp{amount}':{'id':f'sp{amount}','source':'longzhidao-client','name':f'Rương chọn SP · {amount} mảnh','kindId':351,'choices':[{'entityId':r['kindId'],'count':amount}for r in souls]} for amount in (60,10,20)}
 return result

@lru_cache(maxsize=4)
def configuration(key):
 preset=presets().get(key)
 if not preset:raise ValueError('Mẫu rương không tồn tại')
 amount=preset['choices'][0]['count'];icon=710 if amount==10 else 730 if amount==20 else 727
 desc=f'Mở 1 rương: chọn 1 loại mảnh SP, nhận ×{amount} mảnh.'
 return {'kindName':preset['name'],'desc':desc,'imgId':entity(icon)['imgId'],'color':7,'dropListDesc':','.join(str(r['entityId'])+'x'+str(r['count']) for r in preset['choices']),'selectCount':1}

def install_catalog(player):
 boxes=player['shop'].setdefault('randomBoxList',{})
 for amount in (10,20):boxes[str(90000000+amount)]=copy.deepcopy(configuration('sp'+str(amount)))
 # Keep the legacy catalog row so pre-existing reward references can be
 # migrated on login, but never offer it from the admin editor or new rewards.
 boxes['90000030']=copy.deepcopy(configuration('sp20'))
 # Older live data included a hero selection chest that this client cannot
 # actually select. Convert unopened copies to the supported fragment chest.
 for item in player.get('bag',{}).get('items',{}).values():
  if item.get('kindId')==351 and str(item.get('kindName','')).startswith('Rương chọn tướng SP'):
   item.pop('privateBoxConfig',None)
   item.update(configuration('sp20'))

def grant(player,key,count):
 integer(count,'Số rương',1,100)
 insert(player,351,count,{'privateBoxConfig':configuration(key)})
