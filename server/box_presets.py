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
 from .sp_events import role_catalog
 result['spHero']={'id':'spHero','source':'private-server-rule','name':'Rương chọn tướng SP','kindId':351,'choices':[{'entityId':r['roleId'],'count':1,'extra':{'star':3}} for r in role_catalog()]}
 return result

@lru_cache(maxsize=4)
def configuration(key):
 preset=presets().get(key)
 if not preset:raise ValueError('Mẫu rương không tồn tại')
 amount=preset['choices'][0]['count'];hero=key=='spHero'
 icon=724 if hero else 710 if amount==10 else 730 if amount==20 else 727
 desc='Mở 1 rương: chọn 1 tướng SP 3 sao.' if hero else f'Mở 1 rương: chọn 1 loại mảnh SP, nhận ×{amount} mảnh.'
 return {'kindName':preset['name'],'desc':desc,'imgId':entity(icon)['imgId'],'color':7,'dropListDesc':','.join(str(r['entityId'])+('_star_3' if hero else '')+'x'+str(r['count']) for r in preset['choices']),'selectCount':1}

def install_catalog(player):
 boxes=player['shop'].setdefault('randomBoxList',{})
 for amount in (10,20):boxes[str(90000000+amount)]=copy.deepcopy(configuration('sp'+str(amount)))
 boxes['90000030']=copy.deepcopy(configuration('spHero'))

def grant(player,key,count):
 integer(count,'Số rương',1,100)
 insert(player,351,count,{'privateBoxConfig':configuration(key)})
