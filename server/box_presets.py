"""Private, named selection boxes over ENG's per-instance box format (#351)."""
from .inventory import entity,insert
from .state import integer
import copy

def rotation_info(store=None,now=None):
 from .sp_events import role_catalog,rotation_banner
 from .inventory import entity
 banner=rotation_banner(store,now)if store is not None else None
 role_id=banner['roleId']if banner else 105504
 role=next((r for r in role_catalog()if r['roleId']==role_id),None)
 if not role or not role.get('soulId'):raise ValueError('Banner SP cần có mảnh tướng hợp lệ để xoay rương')
 soul=role['soulId'];hero_name=entity(role_id)['kindName']
 return {'banner':banner,'roleId':role_id,'heroName':hero_name,'soulId':soul}

def presets(store=None,now=None):
 info=rotation_info(store,now);banner=info['banner'];soul=info['soulId'];role_id=info['roleId'];hero_name=info['heroName']
 result={f'sp{amount}':{'id':f'sp{amount}','source':'sp-banner-rotation','name':f'Rương chọn SP · {amount} mảnh','kindId':351,'bannerId':banner['id']if banner else None,'bannerName':banner['name']if banner else 'SP mặc định','roleId':role_id,'heroName':hero_name,'choices':[{'entityId':soul,'count':amount}]} for amount in (60,10,20)}
 return result

def configuration(key,store=None):
 preset=presets(store).get(key)
 if not preset:raise ValueError('Mẫu rương không tồn tại')
 amount=preset['choices'][0]['count'];icon=710 if amount==10 else 730 if amount==20 else 727
 desc=f'Mở 1 rương: nhận ×{amount} mảnh theo banner SP đang luân phiên.'
 return {'kindName':preset['name'],'desc':desc,'imgId':entity(icon)['imgId'],'color':7,'dropListDesc':','.join(str(r['entityId'])+'x'+str(r['count']) for r in preset['choices']),'selectCount':1}

def install_catalog(player,store=None):
 boxes=player['shop'].setdefault('randomBoxList',{})
 info=rotation_info(store);soul=info['soulId']
 for amount in (10,20,60):boxes[str(90000000+amount)]=copy.deepcopy(configuration('sp'+str(amount),store))
 # Keep the legacy catalog row so pre-existing reward references can be
 # migrated on login, but never offer it from the admin editor or new rewards.
 boxes['90000030']=copy.deepcopy(configuration('sp20',store))
 # The native SP selectable chest #724 follows this same banner rotation.
 boxes['724']={'dropListDesc':str(soul)+'x60','selectCount':1}
 # Older live data included a hero selection chest that this client cannot
 # actually select. Convert unopened copies to the supported fragment chest.
 for item in player.get('bag',{}).get('items',{}).values():
  if item.get('kindId')==351 and str(item.get('kindName','')).startswith('Rương chọn tướng SP'):
   item.pop('privateBoxConfig',None)
   item.update(configuration('sp20',store))
  elif item.get('kindId')==351 and item.get('kindName')in ('Rương chọn SP · 10 mảnh','Rương chọn SP · 20 mảnh','Rương chọn SP · 60 mảnh'):
   amount=int(item['kindName'].split('·')[1].split()[0])
   item.update(configuration('sp'+str(amount),store))
  elif item.get('kindId')==724:
   item.update(boxes['724'])
 from .inventory import coalesce_sp_shard_boxes
 coalesce_sp_shard_boxes(player)

def grant(player,key,count,store=None):
 integer(count,'Số rương',1,100)
 insert(player,351,count,{'privateBoxConfig':configuration(key,store)})
