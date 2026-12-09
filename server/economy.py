"""Editable private economy layered over ENG shops; never payment attestation."""
import copy,json,time
from functools import lru_cache
from . import liveops
from .state import integer
from .inventory import entity
from .profile import table

KEY='economy:'

def version(store,key):
 if store is None:return 0
 row=store.db.execute('SELECT version FROM ops_records WHERE key=?',(KEY+key,)).fetchone()
 return row[0]if row else 0

def reward_settings(store=None):
 settings=liveops.record(store,KEY+'rewards',{'stars14':[],'stars21':[],'expedition':[{'entityId':2,'count':1,'extra':{}}],'sixExpedition':[{'entityId':2,'count':1,'extra':{}}],'voucherExpiryMinute':1439})
 for key,count in (('stars14',10000),('stars21',20000)):
  settings[key]=[r for r in settings.get(key,[]) if r.get('entityId') not in (1,2)]+[{'entityId':1,'count':count,'extra':{}}]
 return settings

def daily_active_rewards(store=None):
 from .rules import constants
 from .item_actions import description
 def baseline(multiplier,material,letters):
  values={k:[{**r,'count':r['count']*multiplier} for r in description(v)] for k,v in constants('server.TASK.CONSTS.ACTIVE_REWARD_MAP')['daily'].items()}
  for point,letter in zip(sorted(values,key=int),(125,145,151,157)):
   values[point].extend({'entityId':kind,'count':count,'extra':{}} for kind,count in ((121,material),(124,material),(letter,letters)))
  return values
 old=baseline(10,10,1);defaults=baseline(30,30,3)
 legacy={k:[{**r,'count':r['count']*10} for r in description(v)] for k,v in constants('server.TASK.CONSTS.ACTIVE_REWARD_MAP')['daily'].items()}
 saved=liveops.record(store,KEY+'dailyActiveRewards',defaults)
 return {point:copy.deepcopy(defaults[point] if saved.get(point) in (old[point],legacy[point]) else saved.get(point,defaults[point])) for point in defaults}

def star_bonus(store,threshold):return copy.deepcopy(reward_settings(store).get('stars'+str(threshold),[]))
def expedition_bonus(store,six,floor):
 from .expedition import cfg
 return copy.deepcopy(reward_settings(store)['sixExpedition'if six else'expedition'])if floor==cfg(six)['CHALLENGER_COUNT']else[]

def shop_settings(store,kind):
 from .rules import constants
 return liveops.record(store,KEY+'shop:'+str(kind),{'hours':constants('server.SHOP.CONSTS.REFRESH_HOURS_MAP')[str(kind)],'rows':{}})

def base_shop_row(row):
 value=copy.deepcopy(row)
 # ENG uses currency 97 for top arena; shipped shop 13 still references removed 84.
 if value['type']==13 and value['requireEntityId']==84:
  from .rules import constants
  value['requireEntityId']=constants('server.CONSTS.ENTITY_ID.TOP_ARENA_3V3_COIN')
 return value

def shop_rows(store,kind):
 edits=shop_settings(store,kind)['rows']
 return [{**base_shop_row(r),**edits.get(str(r['kindId']),{})}for r in table('shop')if r['type']==kind and edits.get(str(r['kindId']),{}).get('enabled',True)]

def shop_stamp(store,kind):return str(version(store,'shop:'+str(kind)))

def dream_window(store):
 cfg=liveops.configured(store,'dream');active=liveops.is_open(store,'dream')
 if 'start' in cfg:
  w=liveops.window(cfg);return {'start':w['start'],'end':w['end'],'active':active and w['active']}
 from .activities import periods
 _,_,_,_,start,end=periods()
 return {'start':start//1000,'end':end//1000,'active':active}

@lru_cache(maxsize=1)
def sp_title_by_role():
 from .sp_events import role_catalog
 return {r['roleId']:r['titleId'] for r in role_catalog()}

def goods(store=None):
 from .commerce import GOODS
 edits=liveops.record(store,KEY+'goods',{})
 result={k:{**copy.deepcopy(v),**edits.get(str(k),{})}for k,v in GOODS.items()}
 if store is not None and liveops.configured(store,'dream').get('options',{}).get('linkDiceShop',True):
  window=dream_window(store)
  for ident in (5,6):
   row=result[ident];row.update(start=window['start'],end=window['end'],repeat='none',until=0,enabled=row.get('enabled',True) and window['active'],privateDreamShop=True)
 return result

def exchanges(store=None):
 from .commerce import EXCHANGES,DRAGON_RESOURCE_OFFERS
 edits=liveops.record(store,KEY+'exchanges',{})
 result={k:{**copy.deepcopy(v),**edits.get(k,{})}for k,v in EXCHANGES.items()}
 result['exchange']['enabled']=False
 coin_rows=result['privateTicketExchange']['list'];coin_ids={r['id'] for r in coin_rows}
 coin_rows.extend(copy.deepcopy(r) for r in DRAGON_RESOURCE_OFFERS if r['id'] not in coin_ids)
 if store is not None:
  from . import sp_events
  dream_options=liveops.configured(store,'dream').get('options',{})
  row=result['privateRuins']
  if dream_options.get('linkRuins',True):
   window=dream_window(store);row.update(start=window['start'],end=window['end'],repeat='none',until=0,enabled=row.get('enabled',True) and window['active'],limitPeriod='event',privateDreamLinked=True)
  title_by_role=sp_title_by_role();found=set()
  row['list']=[r for r in row['list'] if entity(r['entityId'])['type']!='title']
  for b in sorted(sp_events.config(store)['banners'],key=lambda b:(b['start'],b['id']),reverse=True):
   title=title_by_role.get(b['roleId'])
   if b['enabled'] and b['start']<=time.time() and title and title not in found:
    found.add(title);settings=row.get('titlePricing',{}).get(str(title),{});row['list'].append({'id':5000+title,'entityId':title,'count':1,'price':settings.get('price',888),'maxBuyTimes':settings.get('maxBuyTimes',1),'extra':{}})
    if len(found)==2:break
  banner=sp_events.current(store)
  if banner and 'exchange' in banner:
   result['spWishExchange']={**result['spWishExchange'],**copy.deepcopy(banner['exchange']),'start':banner['start'],'end':banner['end'],'repeat':'none','until':0,'limitPeriod':'event','privateBannerId':banner['id']}
  elif not banner and any('exchange' in b for b in sp_events.config(store)['banners']):
   result['spWishExchange']['enabled']=False
 return result

def active(offer):return liveops.window(offer)['active']

def save(store,body):
 section=body.get('section');expected=body.get('version')
 if section=='dailyActiveRewards':
  original=daily_active_rewards(None);raw=body.get('rewards')
  if not isinstance(raw,dict) or set(raw)!=set(original):raise ValueError('Cần giữ đầy đủ các mốc năng động')
  liveops.put(store,KEY+'dailyActiveRewards',{k:liveops.rewards(raw[k]) for k in original},expected);return
 if section=='rewards':
  value={k:liveops.rewards(body.get(k,[]),allow_empty=True)for k in ('stars14','stars21','expedition','sixExpedition')}
  value['voucherExpiryMinute']=integer(body.get('voucherExpiryMinute',1439),'Phút hết hạn',0,1439)
  liveops.put(store,KEY+'rewards',value,expected);return
 if section=='shop':
  kind=integer(body.get('shopType'),'Shop',1,14);current=shop_settings(store,kind)
  hours=body.get('hours',current['hours'])
  if not isinstance(hours,list)or not hours or sorted(set(hours))!=hours:raise ValueError('Giờ làm mới cần tăng dần, không trùng')
  for hour in hours:integer(hour,'Giờ',0,23)
  rows=copy.deepcopy(current['rows']);changes=body.get('rows',[])
  if not isinstance(changes,list)or len(changes)>1000:raise ValueError('Danh sách shop không hợp lệ')
  source={r['kindId']:base_shop_row(r)for r in table('shop')if r['type']==kind}
  for r in changes:
   ident=integer(r.get('kindId'),'Mã hàng',1)
   if ident not in source:raise ValueError('Mã hàng không thuộc shop')
   out={k:integer(r.get(k,source[ident][k]),k,lo,hi)for k,lo,hi in [('entityId',1,10**9),('requireEntityId',1,10**9),('price',0,10**9),('minCount',1,10**6),('maxCount',1,10**6),('weight',0,10**9),('requireVip',0,16)]}
   out['expireDays']=integer(r.get('expireDays',rows.get(str(ident),{}).get('expireDays',0)),'Hạn dùng (ngày)',0,36500)
   if out['maxCount']<out['minCount']:raise ValueError('Số lượng tối đa phải >= tối thiểu')
   entity(out['entityId']);entity(out['requireEntityId'])
   if entity(out['requireEntityId'])['type']=='role':raise ValueError('Không dùng tướng trong đội làm tiền mua shop')
   if out['requireEntityId']==1:raise ValueError('Vé giới hạn chỉ dùng để đổi vé thường')
   if entity(out['entityId'])['type']=='role':raise ValueError('Shop dùng mảnh/vật phẩm; tướng nguyên dùng gacha/SP')
   out['enabled']=r.get('enabled',True);out['isUnlimit']=r.get('isUnlimit',bool(source[ident]['isUnlimit']))
   if type(out['enabled'])is not bool or type(out['isUnlimit'])is not bool:raise ValueError('Trạng thái không hợp lệ')
   rows[str(ident)]=out
  liveops.put(store,KEY+'shop:'+str(kind),{'hours':hours,'rows':rows},expected);return
 if section=='goods':
  from .commerce import GOODS
  ident=integer(body.get('id'),'Gói',1)
  if ident not in GOODS:raise ValueError('Chỉ sửa gói đã có màn tương thích')
  value={'name':str(body.get('name',GOODS[ident]['name'])).strip()[:80],'cost':integer(body.get('cost'),'Giá Gem',1,10**9),'point':integer(body.get('point'),'Giá vé nạp',1,10**9),'limit':integer(body.get('limit'),'Giới hạn/ngày',1,10000),'rewards':liveops.desc(liveops.rewards(body.get('rewards',[]))),'enabled':body.get('enabled',True)}
  value['allowGem']=body.get('allowGem',True)
  if type(value['enabled'])is not bool or type(value['allowGem'])is not bool:raise ValueError('Trạng thái không hợp lệ')
  if body.get('schedule'):value.update(liveops.schedule(body['schedule']))
  edits=liveops.record(store,KEY+'goods',{});edits[str(ident)]=value
  liveops.put(store,KEY+'goods',edits,expected);return
 if section=='exchanges':
  from .commerce import EXCHANGES
  name=body.get('name')
  if name not in EXCHANGES:raise ValueError('Nhóm đổi không tồn tại')
  value={'enabled':body.get('enabled',True),'list':[]}
  value['limitPeriod']=body.get('limitPeriod',exchanges(store)[name].get('limitPeriod','daily'))
  if value['limitPeriod']not in ('daily','weekly','event'):raise ValueError('Chu kỳ giới hạn cần daily, weekly hoặc event')
  if value['limitPeriod']=='event'and value['enabled']and not body.get('schedule'):raise ValueError('Giới hạn theo sự kiện cần lịch bắt đầu/kết thúc')
  multi=name in ('exchange2','privateTicketExchange','privateResourceExchange')
  if not multi:
   value['moneyId']=integer(body.get('moneyId',EXCHANGES[name]['moneyId']),'Tiền đổi',1);entity(value['moneyId'])
   if entity(value['moneyId'])['type']=='role':raise ValueError('Không dùng tướng trong đội làm tiền đổi')
  if type(value['enabled'])is not bool:raise ValueError('Trạng thái không hợp lệ')
  if body.get('schedule'):value.update(liveops.schedule(body['schedule']))
  rows=body.get('rows',[]);old=({**copy.deepcopy(EXCHANGES[name]),**liveops.record(store,KEY+'exchanges',{}).get(name,{})}['list'] if name=='privateRuins' else exchanges(store)[name]['list'])
  if name=='privateRuins' and isinstance(rows,list):
   pricing=copy.deepcopy(liveops.record(store,KEY+'exchanges',{}).get(name,{}).get('titlePricing',{}))
   for entry in rows:
    ident=entry.get('id',0)
    if type(ident)is int and 5000<=ident<=9999:
     title=ident-5000;loot=liveops.rewards(entry.get('rewards',[]))
     if len(loot)!=1 or loot[0]['entityId']!=title or loot[0]['count']!=1 or entity(title)['type']!='title':raise ValueError('Dòng danh hiệu xoay phải giữ danh hiệu SP tương ứng')
     pricing[str(title)]={'price':integer(entry.get('price'),'Giá danh hiệu',1,10**9),'maxBuyTimes':integer(entry.get('maxBuyTimes'),'Giới hạn danh hiệu',1,10000)}
   value['titlePricing']=pricing
   old=[r for r in old if entity(r['entityId'])['type']!='title']
   rows=[r for r in rows if not 5000<=r.get('id',0)<=9999]
  if not isinstance(rows,list)or not 1<=len(rows)<=50:raise ValueError('Cần 1–50 dòng đổi')
  if [r.get('id')for r in rows[:len(old)]]!=[r['id']for r in old]:raise ValueError('Giữ mã/thứ tự hàng cũ để bảo toàn lượt mua')
  seen=set()
  for r in rows:
   ident=integer(r.get('id'),'Mã dòng',1,100000)
   if name=='exchange2' and 90001<=ident<=90200:raise ValueError('Mã dòng dành cho shop sự kiện')
   if name=='privateTicketExchange' and not 90001<=ident<=90100:raise ValueError('Mã dòng shop vé phải từ 90001 đến 90100')
   if name=='privateResourceExchange' and not 90101<=ident<=90200:raise ValueError('Mã dòng shop tài nguyên phải từ 90101 đến 90200')
   if ident in seen:raise ValueError('Mã dòng bị trùng')
   seen.add(ident);limit=integer(r.get('maxBuyTimes'),'Giới hạn/ngày',1,10000)
   if multi:
    costs=liveops.rewards(r.get('costs',[]))
    if any(entity(c['entityId'])['type']=='role'for c in costs):raise ValueError('Quầy đổi không thu tướng trong đội')
    row={'id':ident,'maxBuyTimes':limit,'needDesc':liveops.desc(costs),'getDesc':liveops.desc(liveops.rewards(r.get('rewards',[])))}
   else:
    loot=liveops.rewards(r.get('rewards',[]))
    if len(loot)!=1 or entity(loot[0]['entityId'])['type']=='role':raise ValueError('Màn đổi này cần đúng một vật phẩm/mảnh')
    row={'id':ident,'maxBuyTimes':limit,'entityId':loot[0]['entityId'],'count':loot[0]['count'],'extra':loot[0]['extra'],'price':integer(r.get('price'),'Giá',1,10**9)}
   value['list'].append(row)
  edits=liveops.record(store,KEY+'exchanges',{});edits[name]=value
  liveops.put(store,KEY+'exchanges',edits,expected);return
 raise ValueError('Mục kinh tế không tồn tại')

def client_script(store):
 """Update native chapter chest previews on login, without modifying APK/IPA."""
 cfg=reward_settings(store);boxes={}
 for row in table('bmap'):
  if not any(row.get('box'+str(i))for i in (1,2,3)):continue
  boxes[str(row['kindId'])]={}
  for threshold,index in ((14,2),(21,3)):
   base=row.get('box'+str(index))or'';bonus=liveops.desc(cfg['stars'+str(threshold)])
   boxes[str(row['kindId'])]['box'+str(index)]=base+(','if base and bonus else'')+bonus
 data=json.dumps(boxes,separators=(',',':'))
 script='''try{(function(B){var R=window.__require||(typeof require==="function"?require:null),D=R("dataApi"),E=R("buildExt"),G=window.__db2Economy||(window.__db2Economy={});G.boxes=B;function apply(){var B=G.boxes;if(!D.bmap||!D.bmap.data)return;for(var id in B){var r=D.bmap.data[id];if(r)for(var k in B[id])r[k]=B[id][k];}}apply();if(!E.__db2Economy){var old=E.hackDataApi;E.hackDataApi=function(){var out=old?old.apply(this,arguments):undefined;apply();return out;};E.__db2Economy=1;}})('''+data+''');}catch(e){}'''

 # Hide the obsolete floating prototype on older clients too, using their existing hot script hook.
 script+='''try{(function(){if(typeof cc==='undefined')return;function hide(){try{var root=cc.Canvas.instance&&cc.Canvas.instance.node;['PrivateTimePeakButton','PrivateTimePeakPanel'].forEach(function(name){var n=root&&root.getChildByName(name);if(n)n.destroy();});}catch(e){}}var P=window.DB2PrivateTimePeak;if(P){P.mount=hide;P.show=hide;}hide();if(!window.__db2HideTimePeak&&cc.director){window.__db2HideTimePeak=true;cc.director.on(cc.Director.EVENT_AFTER_SCENE_LAUNCH,hide);}})();}catch(e){}'''
 script+='''try{(function(){var R=window.__require||(typeof require==="function"?require:null),C=R("serverConfig");C.PLAYER.FUNS.isRobot=function(id){return Number(id)<=0;};})();}catch(e){}'''
 from pathlib import Path
 startup=json.loads((Path(__file__).resolve().parent.parent/'tables/clientRules.json').read_text())['config']
 script+="try{(function(config){var R=window.__require||(typeof require==='function'?require:null),C=R('serverConfig'),E=R('buildExt'),G=window.__db2StartupRules||(window.__db2StartupRules={});G.config=config;function apply(){E.isSimpleAwake=false;var all=G.config;for(var key in all){var parts=key.split('.'),target=C;for(var i=0;i<parts.length-1;i++)target=target[parts[i]];target[parts[parts.length-1]]=JSON.parse(JSON.stringify(all[key]));}}apply();if(!E.__db2StartupRules){var old=E.hackDataApi;E.hackDataApi=function(){var out=old?old.apply(this,arguments):undefined;apply();return out;};E.__db2StartupRules=1;}})("+json.dumps(startup,separators=(',',':'))+');}catch(e){}'
 script+='try{window.__require("serverConfig").TASK.CONSTS.ACTIVE_REWARD_MAP.daily='+json.dumps({k:liveops.desc(v) for k,v in daily_active_rewards(store).items()},separators=(',',':'))+';}catch(e){}'
 script+='try{'+(Path(__file__).with_name('native_compat.js')).read_text()+'}catch(e){}'
 return script


def runtime_config(store):
 """Data-only configuration for the v15 native bridge, never evaluated as code."""
 from .rules import constants
 cfg=reward_settings(store);boxes={}
 for row in table('bmap'):
  if not any(row.get('box'+str(i))for i in (1,2,3)):continue
  boxes[str(row['kindId'])]={}
  for threshold,index in ((14,2),(21,3)):
   base=row.get('box'+str(index))or'';bonus=liveops.desc(cfg['stars'+str(threshold)])
   boxes[str(row['kindId'])]['box'+str(index)]=base+(','if base and bonus else'')+bonus
 from .expedition import cfg as expedition_cfg
 return {'version':15,'contentRevision':16,'endlessMaxFloor':5000,'endlessRevision':2,'maxAwake':constants('server.ROLE.CONSTS.MAX_AWAKE_LEVEL'),'equipmentSlots':len(constants('server.EQUIPMENTS.CONSTS.CAPSULE_ITEM_TYPES')),'chapterBoxes':boxes,'dailyActiveRewards':{k:liveops.desc(v) for k,v in daily_active_rewards(store).items()},'expeditionBonuses':{key:{'floor':expedition_cfg(six)['CHALLENGER_COUNT'],'rewards':expedition_bonus(store,six,expedition_cfg(six)['CHALLENGER_COUNT'])}for key,six in (('normal',False),('six',True))}}
