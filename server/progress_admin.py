"""Per-player progress controls; does not grant or revoke items."""
import json
from .state import integer
from . import endless,expedition,adventure

def ordered_stages(typ):
 big,small=adventure.maps()
 return sorted((r for r in small.values() if big[r['bmapId']]['type']==typ),key=lambda r:(big[r['bmapId']]['rankId'],r['rankId']))

def info(p):
 return {'endless':p['endless']['topPassId'],'endlessMax':max(r['no'] for r in endless.maps().values() if r['bmapId']==401),'expedition':p['expedition']['prePassId'],'expeditionMax':expedition.cfg()['CHALLENGER_COUNT'],'sixExpedition':p['expedition']['preSixPassId'],'sixExpeditionMax':expedition.cfg(True)['CHALLENGER_COUNT'],'stageTypes':{str(t):sum(1 for r in adventure.maps()[1].values() if adventure.maps()[0][r['bmapId']]['type']==t) for t in (1,2,3,4,5,6)}}

def change(store,body):
 player=integer(body.get('player'),'Nhân vật',1);row=store.db.execute('SELECT account FROM players WHERE id=?',(player,)).fetchone()
 if not row:raise ValueError('Không tìm thấy nhân vật')
 p=store.player(row[0]);op=body.get('operation');before=info(p)
 if op=='endless_floor':
  value=integer(body.get('value'),'Tầng Xà Đạo',0,before['endlessMax']);endless.set_top(p,401,value)
  store.db.execute("DELETE FROM pvp_runs WHERE player=? AND mode='endless'",(player,))
 elif op in ('expedition_best','six_expedition_best'):
  six=op=='six_expedition_best';maximum=expedition.cfg(six)['CHALLENGER_COUNT'];value=integer(body.get('value'),'Cửa cao nhất',0,maximum)
  current=p['expedition'][expedition.key(six,'passId')]
  if value<current:raise ValueError('Không thể đặt thấp hơn cửa đang đi; hãy đặt lại lượt đi trước')
  p['expedition'][expedition.key(six,'prePassId')]=value
 elif op in ('expedition_daily','six_expedition_daily'):
  six=op=='six_expedition_daily';state=p['expedition'];state[expedition.key(six,'passId')]=0;state[expedition.key(six,'status')]=1;state[expedition.key(six,'selfInfo')]={'hpMap':{},'mpMap':{}};p['vip'][expedition.counter(six)]=0;p.setdefault('privateExpeditions',{}).pop(expedition.mode(six),None)
  store.db.execute('DELETE FROM pvp_runs WHERE player=? AND mode=?',(player,'expedition:'+expedition.mode(six)))
 elif op=='chapter_boxes':
  chapter=integer(body.get('value'),'Mã chương',1)
  if chapter not in adventure.maps()[0]:raise ValueError('Không tìm thấy chương')
  p['bmapBoxReceivedMap'].pop(str(chapter),None)
 elif op=='adventure_progress':
  typ=integer(body.get('mapType'),'Loại ải',1,6);ordered=ordered_stages(typ);value=integer(body.get('value'),'Số ải đã vượt',0,len(ordered));big,_=adventure.maps();typmap=p['smapStarMap'].setdefault(str(typ),{})
  for i,stage in enumerate(ordered):
   chapter=typmap.setdefault(str(stage['bmapId']),{});key=str(stage['kindId'])
   if i<value:chapter[key]=max(1,chapter.get(key,0))
   else:chapter.pop(key,None)
  store.db.execute('DELETE FROM adventure_runs WHERE player=?',(player,))
 elif op=='daily_stage_attempts':
  typ=integer(body.get('mapType'),'Loại ải',1,6)
  p['smapTimesMap'].pop(str(typ),None);p['vip'].setdefault('resetSmapTimesTimesMap',{}).pop(str(typ),None)
  if typ==5:p['vip']['buyMapType5Times']=0
  store.db.execute('DELETE FROM adventure_runs WHERE player=?',(player,))
 elif op=='standard_shop_refresh':
  from .shops import stock,slot
  kind=integer(body.get('value'),'Loại shop',1,14);key=str(kind)
  p['shop']['goodsMap'][key]=stock(p,kind,store);p['shop']['refreshTimesMap'][key]=0;p['privateShopSlots'][key]=slot(kind,store=store)
 elif op=='offer_shop_purchases':
  from .offer_shops import config
  name=body.get('eventId');shop=next((x for x in config(store)['shops'] if x['id']==name),None)
  if not shop:raise ValueError('Không tìm thấy shop ưu đãi')
  counts=p['privateCommerce'].setdefault('offerCounts',{})
  if shop.get('limitPeriod','event')=='daily':
   day=p['privateDay']+':';counts[name]={k:v for k,v in counts.get(name,{}).items() if not k.startswith(day)}
  else:counts.pop(name,None)
 elif op=='goods_purchases':
  from .economy import goods
  ident=integer(body.get('value'),'Mã gói',1)
  if ident not in goods(store):raise ValueError('Không tìm thấy gói')
  p['privateCommerce']['counts'].pop('goods:'+str(ident),None)
 elif op=='exchange_purchases':
  from .economy import exchanges
  from .commerce import exchange_counts
  name=body.get('eventId');configs=exchanges(store)
  if name not in configs:raise ValueError('Không tìm thấy quầy đổi')
  for item in configs[name]['list']:
   counts,key=exchange_counts(p,name,configs[name],item['id']);counts.pop(key,None)
 elif op=='banner_claims':
  from .sp_events import config,state
  name=body.get('eventId');banner=next((x for x in config(store)['banners'] if x['id']==name),None)
  if not banner:raise ValueError('Không tìm thấy banner SP')
  state(p,banner)['claims']={}
 elif op=='banner_offers_daily':
  from .sp_events import config,state
  name=body.get('eventId');banner=next((x for x in config(store)['banners'] if x['id']==name),None)
  if not banner:raise ValueError('Không tìm thấy banner SP')
  s=state(p,banner);today=p['privateDay'];s['offers']={k:v for k,v in s['offers'].items() if not k.startswith(today+':')}
 elif op=='banner_roll_limits':
  from .sp_events import config,state
  name=body.get('eventId');banner=next((x for x in config(store)['banners'] if x['id']==name),None)
  if not banner:raise ValueError('Không tìm thấy banner SP')
  counter=state(p,banner);counter['luck']=0;counter['gemTimes']=0;counter['gemDay']=p['privateDay']
 elif op=='dream_progress':
  weekly=p['privateActivities']['weekly'];weekly['dream']={'curPos':0,'logs':[]};weekly['dreamTimes']=0
  managed=p['privateActivities'].get('managedDream')
  if managed is not None:managed['dream']={'curPos':0,'logs':[]};managed['times']=0
 elif op=='recruit_progress':
  from .activities import RECRUIT_TICKETS
  name=body.get('eventId')
  if name not in (*RECRUIT_TICKETS,'scorePointStarSign'):raise ValueError('Không tìm thấy loại chiêu mộ')
  p['privateActivities']['weekly']['score'].pop(name,None);p['privateActivities']['weekly']['boxes'].pop(name,None)
  entry=p['privateActivities'].get('recruitProgress',{}).get(name)
  if entry:
   entry.update(score=0,boxes={})
   store.db.execute('DELETE FROM recruit_scores WHERE name=? AND period=? AND player=?',(name,entry['period'],p['id']))
 elif op=='sign_in_progress':
  p['signInDays']=0;p['signInTime']=0;p.pop('privateSignInDay',None)
 elif op=='recruit_boxes':
  from .activities import RECRUIT_TICKETS
  name=body.get('eventId')
  if name not in (*RECRUIT_TICKETS,'scorePointStarSign'):raise ValueError('Không tìm thấy loại chiêu mộ')
  p['privateActivities']['weekly']['boxes'].pop(name,None)
  entry=p['privateActivities'].get('recruitProgress',{}).get(name)
  if entry:entry['boxes']={}
 elif op=='wheel_daily':
  name=body.get('eventId')
  if name!='pay':raise ValueError('Chỉ vòng đặc biệt có ô giới hạn cần mở lại')
  p['privateActivities']['daily']['dial'].pop(name,None)
 elif op=='builtin_event_claims':
  name=body.get('eventId');allowed={'saveGemUpgradeLevel','saveGemUpgradeLevelFree','task_active','privateLogin','upgradeVip','privateSelect','dreamRollQuest','buyCard7day'}
  if name not in allowed:raise ValueError('Sự kiện này chưa hỗ trợ mở lại lượt nhận')
  dto=p['activity']['map'].get(name)
  if not dto or not dto.get('privateClaimPeriod'):raise ValueError('Không có kỳ nhận thưởng hiện tại')
  period=dto['privateClaimPeriod'];p['privateActivities'].setdefault('claims',{}).setdefault(name,{}).pop(period,None)
  store.db.execute('DELETE FROM activity_claims WHERE player=? AND name=? AND period=?',(player,name,period))
 elif op=='custom_event_claims':
  name=body.get('eventId')
  if not isinstance(name,str):raise ValueError('Cần mã sự kiện')
  event=store.db.execute('SELECT data FROM events WHERE id=?',(name,)).fetchone()
  if not event:raise ValueError('Không tìm thấy sự kiện tùy chỉnh')
  from .liveops import window
  period=window(json.loads(event[0]))['period']
  if period=='once':store.db.execute('DELETE FROM event_claims WHERE event=? AND player=?',(name,player))
  else:store.db.execute('DELETE FROM event_window_claims WHERE event=? AND player=? AND period=?',(name,player,period))
  store.db.execute('DELETE FROM event_tier_claims WHERE event=? AND player=? AND period=?',(name,player,period))
 elif op=='endless_daily':
  state=p['endless'];state.update(fruitMapChallengeTimes=0,fruitMapBuyTimes=0,starSignMapChallengeTimes=0,setPursuitTeamTimesMap={});p['vip']['endlessSkipTimes']=0;p['privatePursuitChanges']=0
  store.db.execute("DELETE FROM pvp_runs WHERE player=? AND mode='endless'",(player,))
 else:raise ValueError('Thao tác tiến độ không được hỗ trợ')
 store.save(p);store.audit('admin_progress_change',{'player':player,'operation':op,'mapType':body.get('mapType'),'eventId':body.get('eventId'),'value':body.get('value'),'before':before,'after':info(p)})
 return p
