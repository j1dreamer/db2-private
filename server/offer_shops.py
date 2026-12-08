"""Configurable event offer shops using the original packActivity panel."""
import copy,datetime,json,re,time
from . import liveops
from .state import integer, consume, stack_count
from .adventure import grant

KEY='economy:offer-shops'
PREFIX='privateOfferShop_'
HERO_PREFIX='topUpMoneyNewRole_'

def config(store):
 return liveops.record(store,KEY,{'nextId':1500000000,'shops':[]})

def version(store):
 row=store.db.execute('SELECT version FROM ops_records WHERE key=?',(KEY,)).fetchone()
 return row[0] if row else 0

def apply_reference_prices(store,body):
 from .offer_reference import presets
 cfg=copy.deepcopy(config(store));ident=str(body.get('id',''));preset_id=str(body.get('preset',''))
 shop=next((s for s in cfg['shops'] if s['id']==ident),None)
 preset=next((p for p in presets() if p['id']==preset_id),None)
 if not shop or not preset:raise ValueError('Không tìm thấy shop hoặc mẫu X7')
 if shop.get('kind','offer')!=preset['kind']:raise ValueError('Loại shop không khớp mẫu X7')
 rows=shop['rows'];reference=preset['rows']
 if len(rows)!=len(reference) or any((r['currency']=='free')!=(p['currency']=='free') for r,p in zip(rows,reference)):
  raise ValueError('Số mốc hoặc vị trí quà miễn phí không khớp mẫu; hãy chỉnh tay để giữ đúng gói')
 for row,ref in zip(rows,reference):row['currency']=ref['currency'];row['price']=ref['price']
 liveops.put(store,KEY,cfg,body.get('version'))

def period_start(shop,now=None):
 now=time.time() if now is None else now
 start=shop['start'];seconds=shop.get('cycleHours',0)*3600
 return start+max(0,int((now-start)//seconds))*seconds if seconds else start

def next_reset(shop,now=None):
 seconds=shop.get('cycleHours',0)*3600
 return min(shop['end'],period_start(shop,now)+seconds) if seconds else shop['end']

def save(store,body):
 cfg=config(store); ident=str(body.get('id',''))
 if not re.fullmatch(r'[A-Za-z0-9_-]{1,48}',ident):raise ValueError('Mã shop không hợp lệ')
 old=next((s for s in cfg['shops'] if s['id']==ident),None)
 name=str(body.get('name','')).strip()
 if not name or len(name)>100:raise ValueError('Tên shop cần từ 1 đến 100 ký tự')
 enabled=body.get('enabled',True)
 if type(enabled)is not bool:raise ValueError('Trạng thái shop không hợp lệ')
 limit_period=body.get('limitPeriod',old.get('limitPeriod','event') if old else 'event')
 if limit_period not in ('daily','event'):raise ValueError('Chu kỳ giới hạn không hợp lệ')
 previous=old.get('limitPeriod','event') if old else None
 schedule=liveops.schedule(body.get('schedule'))
 if schedule['repeat']!='none':raise ValueError('Shop này dùng lịch không lặp; tạo shop mới cho kỳ mới')
 kind=body.get('kind',old.get('kind','offer') if old else 'offer')
 if kind not in ('offer','newHero','limited') or old and kind!=old.get('kind','offer'):raise ValueError('Loại shop không hợp lệ')
 if kind=='newHero' and limit_period!='daily':raise ValueError('Hero Mới phải reset lượt mua mỗi ngày')
 heroes=body.get('heroes',[]) if kind=='newHero' else []
 if kind=='newHero':
  from .inventory import entity
  if not isinstance(heroes,list) or not 1<=len(heroes)<=30:raise ValueError('Chọn 1–30 tướng xoay vòng')
  heroes=[integer(x,'Tướng',1) for x in heroes]
  if any(entity(x)['type']!='role' for x in heroes):raise ValueError('Danh sách tướng không hợp lệ')
 rows=body.get('rows')
 if not isinstance(rows,list) or not 1<=len(rows)<=30:raise ValueError('Shop cần từ 1 đến 30 mốc bán')
 oldids=[r['id'] for r in old['rows']] if old else []
 if [r.get('id') for r in rows[:len(oldids)]]!=oldids:raise ValueError('Không thể xóa hoặc đổi thứ tự mốc đã lưu; hãy tắt mốc')
 normalized=[]
 for index,row in enumerate(rows):
  if not isinstance(row,dict):raise ValueError('Mốc bán không hợp lệ')
  if index<len(oldids):rid=oldids[index]
  else:
   if row.get('id') not in (None,0):raise ValueError('Mốc mới không được tự đặt mã')
   rid=cfg['nextId'];cfg['nextId']+=1
   if rid>=2000000000:raise ValueError('Đã hết mã hàng')
  mode=row.get('currency')
  if mode not in ('gem','voucher','free'):raise ValueError('Chọn Gem, vé hoặc miễn phí')
  active=row.get('enabled',True)
  if type(active)is not bool:raise ValueError('Trạng thái mốc không hợp lệ')
  rotation=liveops.rewards(row.get('rotationRewards',[]),allow_empty=True) if kind=='newHero' else []
  if rotation and len(rotation)!=len(heroes):raise ValueError('Mỗi tướng cần đúng một quà xoay vòng ở mỗi mốc đã chọn')
  normalized.append({'id':rid,'enabled':active,'currency':mode,'price':0 if mode=='free' else integer(row.get('price'),'Giá',1,10**9),'limit':1 if mode=='free' else integer(row.get('limit'),'Giới hạn mua',1,10**6),'rewards':liveops.rewards(row.get('rewards')),'rotationRewards':rotation})
 cycle_hours=integer(body.get('cycleHours',old.get('cycleHours',0) if old else 0),'Thời lượng kỳ (giờ)',0,8760) if limit_period=='event' else 0
 icon_image=str(body.get('iconImage',old.get('iconImage','') if old else ''))
 if icon_image and (not icon_image.isdigit() or int(icon_image) not in (101,102,103,104,105,106,107,108,109,110,111,112,113,121,122,123,124,125,126,127,128,129,130,131,132,133,134,135,136)):raise ValueError('Icon shop không hợp lệ')
 item={'id':ident,'name':name,'enabled':enabled,'limitPeriod':limit_period,'cycleHours':cycle_hours,'kind':kind,'heroes':heroes,'iconImage':icon_image,'itemResId':integer(body.get('itemResId',old.get('itemResId',2) if old else 2),'Màu mốc',1,8),'leftResId':integer(body.get('leftResId',old.get('leftResId',4) if old else 4),'Ảnh trái',1,16),**schedule,'rows':normalized}
 if kind=='newHero' and enabled:
  for other in cfg['shops']:
   if other['id']!=ident and other.get('kind')=='newHero' and other.get('enabled') and item['start']<other['end'] and other['start']<item['end']:raise ValueError('Lịch Hero Mới đang trùng shop khác')
 item['legacyEventStart']=old.get('legacyEventStart',old['start']) if old else item['start']
 if old and previous=='event' and limit_period=='daily':
  item['dailyCarryDate']=datetime.datetime.fromtimestamp(time.time(),liveops.ZONE).date().isoformat()
 elif old and old.get('dailyCarryDate'):
  item['dailyCarryDate']=old['dailyCarryDate']
 # Re-key each player's current count atomically when the administrator
 # changes mode or cycle length. No purchase allowance is granted by editing.
 if old and (previous!=limit_period or (limit_period=='event' and old.get('cycleHours',0)!=cycle_hours)):
  expected=body.get('version')
  if expected is not None and expected!=version(store):raise ValueError('Dữ liệu đã được sửa ở cửa sổ khác. Làm mới rồi thử lại.')
  today=datetime.datetime.fromtimestamp(time.time(),liveops.ZONE).date().isoformat()
  for record in store.db.execute('SELECT id,data FROM players').fetchall():
   p=json.loads(record['data']);counts=p.get('privateCommerce',{}).get('offerCounts',{}).get(ident)
   if not counts:continue
   source={**p,'privateDay':today}
   for row in normalized:
    count=used(source,old,row)
    counts[count_key(source,item,row)]=count
   store.db.execute('UPDATE players SET data=? WHERE id=?',(json.dumps(p,ensure_ascii=False),record['id']))
 if old:cfg['shops'][cfg['shops'].index(old)]=item
 else:
  if len(cfg['shops'])>=100:raise ValueError('Tối đa 100 shop')
  cfg['shops'].append(item)
 liveops.put(store,KEY,cfg,body.get('version'))

def count_key(p,shop,row):
 if shop.get('limitPeriod','event')=='daily':return str(p.get('privateDay',''))+':'+str(row['id'])
 return 'period:'+str(period_start(shop))+':'+str(row['id'])

def used(p,shop,row):
 counts=p.get('privateCommerce',{}).get('offerCounts',{}).get(shop['id'],{})
 key=count_key(p,shop,row)
 if key in counts:return counts[key]
 if shop.get('limitPeriod')=='daily' and p.get('privateDay')==shop.get('dailyCarryDate'):
  return counts.get('period:'+str(period_start(shop))+':'+str(row['id']),counts.get(str(row['id']),0))
 if shop.get('limitPeriod','event')=='event' and period_start(shop)==shop.get('legacyEventStart',shop['start']):
  return counts.get(str(row['id']),0)
 return 0

def rotation_index(shop,now=None):
 now=time.time() if now is None else now
 today=datetime.datetime.fromtimestamp(now,liveops.ZONE).date()
 start=datetime.datetime.fromtimestamp(shop['start'],liveops.ZONE).date()
 return max(0,(today-start).days)%len(shop['heroes'])

def row_rewards(shop,row,now=None):
 rewards=list(row['rewards'])
 if shop.get('kind')=='newHero' and row.get('rotationRewards'):
  rewards[0]=row['rotationRewards'][rotation_index(shop,now)]
 return rewards

def active_shops(store,now=None):
 """Tie the two recruitment ticket shops to the matching event window."""
 from .offer_reference import presets
 from .activities import periods
 now=time.time() if now is None else now
 _,_,_,_,week_start,week_end=periods();stored=copy.deepcopy(config(store)['shops']);out=[];selected=set()
 links=[('scorePoint2',91,'x7_daily_black',1499999800),('scorePoint3',92,'x7_daily_saiyan',1499999810)]
 references={p['id']:p for p in presets()}
 def matches(shop,ticket):
  return shop.get('kind')=='limited' and any(r.get('currency')!='free' and any(x['entityId']==ticket for x in r.get('rewards',[])) for r in shop.get('rows',[]))
 for name,ticket,preset_id,base in links:
  cfg=liveops.configured(store,name)
  if not liveops.is_open(store,name,now):continue
  w=liveops.window(cfg,now) if 'start' in cfg else {'active':True,'start':week_start//1000,'end':week_end//1000}
  if not w['active']:continue
  matching=[s for s in stored if matches(s,ticket)]
  if matching:
   shop=matching[0];selected.update(s['id'] for s in matching)
  else:
   ref=references[preset_id];shop={**ref,'id':'auto_'+preset_id,'rows':[{**r,'id':base+i,'rotationRewards':[]} for i,r in enumerate(ref['rows'])],'limitPeriod':'daily','cycleHours':0}
  shop.update(enabled=True,start=int(w['start']),end=int(w['end']),repeat='none',until=0)
  out.append(shop)
 for shop in stored:
  if shop['id'] in selected or any(matches(shop,ticket) for _,ticket,_,_ in links):continue
  out.append(shop)
 return out

def catalog(store,p):
 out={}
 for shop in active_shops(store):
  if not liveops.window(shop)['active']:continue
  for row in shop['rows']:
   if not row['enabled'] or row['currency']=='free':continue
   ident=row['id'];price=row['price'];gem=row['currency']=='gem'
   out[str(ident)]={'id':ident,'name':shop['name'],'price':price,'privateCostGem':price if gem else 0,'needPoint':price if not gem else 0,'show':str(price)+(' Gem' if gem else ' vé'),'gem':0,'gift':0,'priceRate':1,'isNoUsePoint':gem,'privateOfferShopId':shop['id'],'privateOfferVoucherOnly':not gem,'desc':'Giới hạn '+str(row['limit'])+(' lượt/ngày' if shop.get('limitPeriod')=='daily' else ' lượt trong kỳ')}
 return out

def refresh(store,p):
 from .activities import event
 maps=p['activity']['map']
 for key in list(maps):
  if key.startswith(PREFIX) or key.startswith(HERO_PREFIX):maps.pop(key)
 for shop in active_shops(store):
  w=liveops.window(shop)
  if not w['active']:continue
  rows=[];reach={}
  for row in shop['rows']:
   if not row['enabled']:continue
   count=used(p,shop,row);key=('free_' if row['currency']=='free' else 'buyGoods_')+str(row['id']);reach[key]=count
   status=(2 if row['currency']=='free' else 1) if count<row['limit'] else 3
   rows.append({'dropListDesc':liveops.desc(row_rewards(shop,row)),'needMap':{key:count+1},'status':status,'desc':('Còn $2 lượt' if shop.get('kind')=='newHero' else 'Đã mua '+str(count)+'/'+str(row['limit'])+' · Còn '+str(max(0,row['limit']-count))+(' hôm nay' if shop.get('limitPeriod')=='daily' else ' trong kỳ')),'buyMaxTimes':row['limit'],'buyTimes':count})
  if rows:
   end=next_reset(shop) if shop.get('limitPeriod')=='event' else w['end']
   if shop.get('kind')=='newHero':
    from .inventory import entity
    now=datetime.datetime.fromtimestamp(time.time(),liveops.ZONE);tomorrow=(now.replace(hour=0,minute=0,second=0,microsecond=0)+datetime.timedelta(days=1)).timestamp();end=min(end,int(tomorrow))
    name=HERO_PREFIX+shop['id'];class_id=entity(shop['heroes'][rotation_index(shop)])['classId'];maps[name]=event(name,'buyGoods',w['start']*1000,end*1000,reach,rows,classId=class_id,desc=shop['name'])
   else:
    name=PREFIX+shop['id'];maps[name]=event(name,'buyGoods',w['start']*1000,end*1000,reach,rows,resId=109 if shop.get('kind')=='limited' else 135,leftResId=shop.get('leftResId',4),itemResId=shop.get('itemResId',2),desc=shop['name'])

def purchase(store,p,action,args):
 ident=integer(args.get('id') if action=='buyGemGoods' else args.get('goodsId'),'Mã gói',1,2000000000)
 for shop in active_shops(store):
  row=next((r for r in shop['rows'] if r['id']==ident),None)
  if not row:continue
  if not liveops.window(shop)['active'] or not row['enabled']:raise ValueError('Gói đang đóng hoặc ngoài lịch')
  count=used(p,shop,row)
  if count>=row['limit']:raise ValueError('Gói đã hết lượt mua trong kỳ')
  if row['currency']=='free':raise ValueError('Hãy dùng nút nhận quà')
  if row['currency']=='gem':
   if action!='buyGemGoods' or integer(args.get('costGem'),'Giá Gem',1)!=row['price']:raise ValueError('Giá hoặc loại tiền không khớp')
   consume(p,102,row['price'])
  else:
   if action!='costTopUpPoint':raise ValueError('Gói này chỉ mua bằng vé thường')
   kinds=(2,);remaining=row['price']
   if sum(stack_count(p,k) for k in kinds)<remaining:raise ValueError('Không đủ vé')
   for kind in kinds:
    take=min(remaining,stack_count(p,kind))
    if take:consume(p,kind,take);remaining-=take
  result=grant(p,row_rewards(shop,row));p.setdefault('privateCommerce',{}).setdefault('offerCounts',{}).setdefault(shop['id'],{})[count_key(p,shop,row)]=count+1
  p.setdefault('buyGoodsTimesMap',{})[str(ident)]=p.get('buyGoodsTimesMap',{}).get(str(ident),0)+1
  return result
 raise ValueError('Gói không tồn tại')


def claim_free(store,p,name,index):
 shop=next((x for x in active_shops(store) if (HERO_PREFIX if x.get('kind')=='newHero' else PREFIX)+x['id']==name),None)
 if not shop or not liveops.window(shop)['active']:raise ValueError('Shop đã đóng')
 rows=[r for r in shop['rows'] if r['enabled']]
 if not 0<=index<len(rows):raise ValueError('Quà không tồn tại')
 row=rows[index]
 if row['currency']!='free' or used(p,shop,row)>=row['limit']:raise ValueError('Quà không còn nhận được')
 result=grant(p,row_rewards(shop,row))
 p.setdefault('privateCommerce',{}).setdefault('offerCounts',{}).setdefault(shop['id'],{})[count_key(p,shop,row)]=used(p,shop,row)+1
 return result
