"""Configurable event offer shops using the original packActivity panel."""
import datetime,json,re,time
from . import liveops
from .state import integer, consume, stack_count
from .adventure import grant

KEY='economy:offer-shops'
PREFIX='privateOfferShop_'

def config(store):
 return liveops.record(store,KEY,{'nextId':1500000000,'shops':[]})

def version(store):
 row=store.db.execute('SELECT version FROM ops_records WHERE key=?',(KEY,)).fetchone()
 return row[0] if row else 0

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
  if mode not in ('gem','voucher'):raise ValueError('Chọn Gem hoặc vé')
  active=row.get('enabled',True)
  if type(active)is not bool:raise ValueError('Trạng thái mốc không hợp lệ')
  normalized.append({'id':rid,'enabled':active,'currency':mode,'price':integer(row.get('price'),'Giá',1,10**9),'limit':integer(row.get('limit'),'Giới hạn mua',1,10**6),'rewards':liveops.rewards(row.get('rewards'))})
 cycle_hours=integer(body.get('cycleHours',old.get('cycleHours',0) if old else 0),'Thời lượng kỳ (giờ)',0,8760) if limit_period=='event' else 0
 item={'id':ident,'name':name,'enabled':enabled,'limitPeriod':limit_period,'cycleHours':cycle_hours,**schedule,'rows':normalized}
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

def catalog(store,p):
 out={}
 for shop in config(store)['shops']:
  if not liveops.window(shop)['active']:continue
  for row in shop['rows']:
   if not row['enabled']:continue
   ident=row['id'];price=row['price'];gem=row['currency']=='gem'
   out[str(ident)]={'id':ident,'name':shop['name'],'price':price,'privateCostGem':price if gem else 0,'needPoint':price if not gem else 0,'show':str(price)+(' Gem' if gem else ' vé'),'gem':0,'gift':0,'priceRate':1,'isNoUsePoint':gem,'privateOfferShopId':shop['id'],'privateOfferVoucherOnly':not gem,'desc':'Giới hạn '+str(row['limit'])+(' lượt/ngày' if shop.get('limitPeriod')=='daily' else ' lượt trong kỳ')}
 return out

def refresh(store,p):
 from .activities import event
 maps=p['activity']['map']
 for key in list(maps):
  if key.startswith(PREFIX):maps.pop(key)
 for shop in config(store)['shops']:
  w=liveops.window(shop)
  if not w['active']:continue
  rows=[];reach={}
  for row in shop['rows']:
   if not row['enabled']:continue
   count=used(p,shop,row);key='buyGoods_'+str(row['id']);reach[key]=count
   rows.append({'dropListDesc':liveops.desc(row['rewards']),'needMap':{key:count+1},'status':1 if count<row['limit'] else 3,'desc':'Đã mua '+str(count)+'/'+str(row['limit'])+' · Còn '+str(max(0,row['limit']-count))+(' hôm nay' if shop.get('limitPeriod')=='daily' else ' trong kỳ'),'buyMaxTimes':row['limit'],'buyTimes':count})
  if rows:
   name=PREFIX+shop['id'];end=next_reset(shop) if shop.get('limitPeriod')=='event' else w['end'];maps[name]=event(name,'buyGoods',w['start']*1000,end*1000,reach,rows,resId=135,desc=shop['name'])

def purchase(store,p,action,args):
 ident=integer(args.get('id') if action=='buyGemGoods' else args.get('goodsId'),'Mã gói',1,2000000000)
 for shop in config(store)['shops']:
  row=next((r for r in shop['rows'] if r['id']==ident),None)
  if not row:continue
  if not liveops.window(shop)['active'] or not row['enabled']:raise ValueError('Gói đang đóng hoặc ngoài lịch')
  count=used(p,shop,row)
  if count>=row['limit']:raise ValueError('Gói đã hết lượt mua trong kỳ')
  if row['currency']=='gem':
   if action!='buyGemGoods' or integer(args.get('costGem'),'Giá Gem',1)!=row['price']:raise ValueError('Giá hoặc loại tiền không khớp')
   consume(p,102,row['price'])
  else:
   if action not in ('costTopUpPoint','costTopUpPoint2'):raise ValueError('Gói này chỉ mua bằng vé')
   kinds=(1,) if action=='costTopUpPoint2' else (1,2);remaining=row['price']
   if sum(stack_count(p,k) for k in kinds)<remaining:raise ValueError('Không đủ vé')
   for kind in kinds:
    take=min(remaining,stack_count(p,kind))
    if take:consume(p,kind,take);remaining-=take
  result=grant(p,row['rewards']);p.setdefault('privateCommerce',{}).setdefault('offerCounts',{}).setdefault(shop['id'],{})[count_key(p,shop,row)]=count+1
  p.setdefault('buyGoodsTimesMap',{})[str(ident)]=p.get('buyGoodsTimesMap',{}).get(str(ident),0)+1
  return result
 raise ValueError('Gói không tồn tại')
