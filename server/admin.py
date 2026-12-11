"""Authenticated administration over the same SQLite state as game RPCs."""
import copy,datetime,hashlib,hmac,json,math,secrets,sqlite3,time,unicodedata
from functools import lru_cache
from pathlib import Path
from aiohttp import web
from . import liveops
from . import provenance
from .inventory import entities
from .state import delta,snapshot,integer
ROOT=Path(__file__).resolve().parents[1]

@lru_cache(None)
def labels():return json.loads((ROOT/'tables/adminLabels.json').read_text(encoding='utf-8'))
@lru_cache(None)
def images():
 p=ROOT/'web/assets/item-icons.json'
 return json.loads(p.read_text(encoding='utf-8'))if p.exists()else{}

def search_key(value):return ''.join(c for c in unicodedata.normalize('NFKD',str(value).casefold().replace('đ','d'))if not unicodedata.combining(c))

def item_view(row,detail=False):
 k=row['kindId'];label=labels().get(str(k),{});out={'id':k,'name':label.get('name',row['kindName']),'originalName':row['kindName'],'description':label.get('description',row.get('desc','')),'type':row['type'],'color':row.get('color',0),'image':images().get(str(k)),'imgId':row.get('imgId'),'price':row.get('price',0),'maxStack':row.get('maxNum',-1)}
 out['dataSource']=provenance.item_source(k);out['translationSource']={'name':label.get('nameSource','source-text-untranslated'),'description':label.get('descriptionSource','source-text-untranslated')}
 if row['type']=='role':out['grade']={2:'S',3:'SS',4:'SSS',5:'SP'}.get(row.get('group'),'')
 if detail:
  out['definition']=row
  if row['type']=='box':
   from .catalog_audit import box_preview
   out['box']=box_preview(row)
 return out

def query_integer(req,key,default):
 try:return int(req.query.get(key,default))
 except (TypeError,ValueError):return default

def page_args(req):
 page=max(1,query_integer(req,'page',1));limit=min(100,max(1,query_integer(req,'limit',24)))
 return page,limit

def stamp(store):
 from .sp_events import config
 from .economy import goods,exchanges
 from .offer_shops import config as offer_config,period_start as offer_period_start
 now=time.time();rows=[(key,liveops.window(value,now))for key,value in [(('goods:'+str(k)),v)for k,v in goods(store).items()]+list(exchanges(store).items())if'start'in value]+[('sp:'+b['id'],liveops.window(b,now))for b in config(store)['banners']]+[(e['id'],liveops.window(e,now))for e in liveops.custom_events(store)]
 rows += [('offer:'+s['id'],liveops.window(s,now),offer_period_start(s,now) if s.get('limitPeriod')=='event' and liveops.window(s,now)['active'] else None) for s in offer_config(store)['shops']]
 for key in liveops.TEMPLATES:
  cfg=liveops.configured(store,key)
  if 'start'in cfg:rows.append((key,liveops.window(cfg,now)))
 day=datetime.datetime.fromtimestamp(now,liveops.ZONE).date().isoformat()
 from .lobby import stamp as lobby_stamp
 from .gacha_rotation import POOLS,state as rotation_state
 from .wish_rotation import state as wish_rotation_state
 rotations=[(pool,rotation_state(store,pool,now)['index']) for pool in POOLS]
 return hashlib.sha256(json.dumps([lobby_stamp(store),store.db.execute("SELECT coalesce(sum(version),0)FROM ops_records WHERE key LIKE 'activity:%'OR key LIKE 'event-revision:%'OR key LIKE 'wheel-prizes%'OR key='sp-banners'OR key LIKE 'economy:%'OR key LIKE 'gacha-rotation:%'OR key LIKE 'pool-revision:%'OR key='summon-wish-rotation'").fetchone()[0],day,rows,rotations,wish_rotation_state(store,now)['index']],sort_keys=True).encode()).hexdigest()

class Admin:
 def __init__(self,store,token,online_ids,flush):self.store=store;self.token=token;self.online_ids=online_ids;self.flush=flush;self.started=time.time()
 def auth(self,req):
  supplied=req.headers.get('X-DB2-Admin-Token')
  if supplied is None:
   auth=req.headers.get('Authorization','');supplied=auth[7:]if auth.startswith('Bearer ')else''
  if not hmac.compare_digest(supplied.encode(),self.token.encode()):raise web.HTTPUnauthorized(text='Token quản trị không đúng hoặc phiên đã kết thúc')
 def snapshots(self):
  ids=self.online_ids()
  return {r['id']:json.loads(r['data'])for r in self.store.db.execute('SELECT id,data FROM players')if r['id']in ids}
 def sync(self,before):
  for pid,old in before.items():
   p=self.store.player(old['userId'])
   if not p:continue
   p['privateOpsStamp']=stamp(self.store);self.store.save(p)
   payload=delta(old,p,'admin.sync');payload.setdefault('extra',{})['goodsList']=p['extra']['goodsList'];payload.pop('privateOpsStamp',None)
   if len(payload)>2:self.store.notify(p['userId'],'onSync',payload)
  self.flush()
 def tick(self):
  snapshots=self.snapshots()
  from .sp_events import settle
  settle(self.store)
  from .recruit_ranking import backfill,settle as settle_recruit
  backfill(self.store)
  settle_recruit(self.store)
  mark=stamp(self.store);before={pid:p for pid,p in snapshots.items()if p.get('privateOpsStamp')!=mark}
  if before:
   with self.store.transaction():self.sync(before)
 async def get(self,req):
  self.auth(req)
  try:return web.json_response(self.read(req))
  except (ValueError,KeyError,TypeError)as e:return web.json_response({'error':str(e)},status=400)
 def raw_players(self):return [json.loads(r[0])for r in self.store.db.execute('SELECT data FROM players ORDER BY id DESC')]
 def read(self,req):
  s=self.store;path=req.path;now=int(time.time())
  if path=='/admin/system':
   database=s.db.execute('PRAGMA database_list').fetchone()[2]
   from .system_stats import snapshot
   return snapshot(database)
  if path=='/admin/box-presets':
   from .box_presets import presets
   return {'presets':[{**r,'choices':[{**v,'item':item_view(entities()[v['entityId']])}for v in r['choices']]}for r in presets(s).values()]}
  if path=='/admin/catalog':
   q=search_key(req.query.get('q','').strip()[:100]);typ=req.query.get('type','');color=req.query.get('color','');page,limit=page_args(req)
   all_rows=list(entities().values());groups={'artifact':('artifact','artifactFragment'),'fruit':('fruit','fruitFragment'),'ship':('ship','shipFragment')};selected=groups.get(typ,(typ,));matches=[r for r in all_rows if(not typ or r['type'] in selected)and(not color or str(r.get('color'))==color)and(not q or q in search_key(str(r['kindId'])+' '+r['kindName']+' '+labels().get(str(r['kindId']),{}).get('name','')))];matches.sort(key=lambda r:r['kindId'])
   hidden={v for group in groups.values() for v in group[1:]};types={t:sum(r['type'] in groups.get(t,(t,)) for r in all_rows)for t in sorted({r['type']for r in all_rows}-hidden)}
   if req.query.get('group')=='1':
    grouped={}
    fragment_owner={r['fragmentId']:r['kindId'] for r in all_rows if r['type'] in ('artifact','fruit','ship') and r.get('fragmentId') in entities()}
    compact_types={'fragment':'Mảnh kỹ năng & vật liệu','evolutionItem':'Vật liệu tiến hoá','soul':'Mảnh tướng'}
    for r in matches:
     key=('role',r['classId']) if r['type']=='role' and r.get('classId') is not None else ('category',r['type']) if r['type'] in compact_types else ('item',fragment_owner.get(r['kindId'],r['kindId']))
     grouped.setdefault(key,[]).append(r)
    rows=list(grouped.values());items=[]
    for variants in rows[(page-1)*limit:page*limit]:
     view=item_view(variants[0])
     if len(variants)>1:
      view['variants']=[item_view(r)for r in variants]
      if variants[0]['type'] in compact_types:view['groupName']=compact_types[variants[0]['type']]
     items.append(view)
    return {'items':items,'total':len(rows),'itemTotal':len(matches),'page':page,'pages':max(1,math.ceil(len(rows)/limit)),'colors':sorted({r.get('color',0)for r in all_rows}),'types':types}
   return {'items':[item_view(r)for r in matches[(page-1)*limit:page*limit]],'total':len(matches),'page':page,'pages':max(1,math.ceil(len(matches)/limit)),'colors':sorted({r.get('color',0)for r in all_rows}),'types':types}
  if path.startswith('/admin/catalog/'):
   from .inventory import entity
   return item_view(entity(int(req.match_info['id'])),True)
  if path=='/admin/overview':
   players=self.raw_players();online=self.online_ids();events=liveops.custom_events(s);recent=self.audit('',8);draws=0
   from . import sp_events
   active_sp=sp_events.current(s,now);sp_open=liveops.is_open(s,'privateSpWish',now);sp_icon=liveops.configured(s,'privateSpWish').get('showIcon',True)
   banner={'id':active_sp['id'],'name':active_sp['name'],'end':active_sp['end'],'iconVisible':sp_icon} if active_sp else {'id':None,'name':'SP mặc định · Broly','end':None,'iconVisible':sp_icon} if sp_open and not sp_events.config(s)['banners'] else None
   for r in s.db.execute("SELECT detail FROM audit WHERE action IN('draw','gacha') AND created>?",(now-86400,)):
    try:draws+=json.loads(r[0]).get('count',1)
    except (ValueError,TypeError):pass
   errors=s.db.execute("SELECT count(*)FROM audit WHERE action='client_error'AND created>?",(now-86400,)).fetchone()[0]
   series=[]
   for i in range(6,-1,-1):
    day=(datetime.datetime.fromtimestamp(now,liveops.ZONE)-datetime.timedelta(days=i)).replace(hour=0,minute=0,second=0,microsecond=0);a=int(day.timestamp());count=s.db.execute('SELECT count(*)FROM audit WHERE created>=?AND created<?',(a,a+86400)).fetchone()[0];series.append({'date':day.date().isoformat(),'count':count})
   return {'activeSpBanner':banner,'stats':{'players':len(players),'online':len(online),'activeEvents':sum(liveops.window(e)['active']for e in events),'builtinOpen':sum(liveops.is_open(s,k)for k in liveops.TEMPLATES),'draws24h':draws,'errors24h':errors,'items':len(entities())},'recentPlayers':[self.player_summary(p,online)for p in players[:5]],'recentAudit':recent['items'],'series':series,'upcomingEvents':[self.event_view(e)for e in sorted(events,key=lambda e:liveops.window(e)['start'])if not e.get('deleted')and liveops.window(e)['end']>now][:5],'version':liveops.revision(s),'serverTime':now,'uptime':int(time.time()-self.started),'timezone':'Asia/Ho_Chi_Minh'}
  if path=='/admin/players':
   q=search_key(req.query.get('q','')[:100]);page,limit=page_args(req);online=self.online_ids();rows=[p for p in self.raw_players()if q in search_key(str(p['id'])+' '+p['name']+' '+p['userName'])];mode=req.query.get('status','')
   if mode=='online':rows=[p for p in rows if p['id']in online]
   return {'items':[self.player_summary(p,online)for p in rows[(page-1)*limit:page*limit]],'total':len(rows),'page':page,'pages':max(1,math.ceil(len(rows)/limit))}
  if path.startswith('/admin/players/'):
   pid=int(req.match_info['id']);row=s.db.execute('SELECT account FROM players WHERE id=?',(pid,)).fetchone()
   if not row:raise ValueError('Không tìm thấy người chơi')
   p=s.player(row[0]);bag=[];team=[]
   for slot,r in p['bag']['items'].items():bag.append({**item_view(entities()[r['kindId']]),'slot':slot,'count':r['count'],'instance':r})
   for slot,r in p['team']['roles'].items():team.append({**item_view(entities()[r['kindId']]),'slot':slot,'count':1,'instance':r})
   from .progress_admin import info as progress_info
   return {'player':self.player_summary(p,self.online_ids()),'bag':bag,'team':team,'profile':p,'progress':progress_info(p)}
  if path=='/admin/event-references':
   from .event_references import catalog
   return catalog()
  if path=='/admin/provenance':return provenance.summary()
  if path=='/admin/events':
   from .offer_reference import topup_preset
   events=[self.event_view(e)for e in liveops.custom_events(s)if not e.get('deleted')];templates=self.templates()
   ids={int(r['entityId'])for event in events+templates for group in event['rewardGroups']for r in group['items']}
   return {'events':events,'templates':templates,'topupPreset':topup_preset(),'rewardItems':[item_view(entities()[kind])for kind in sorted(ids)],**self.sp_data(),'eventMetrics':[{'id':key,'label':label}for key,label in liveops.EVENT_METRICS.items()],'version':liveops.revision(s)}
  if path=='/admin/inventory':
   from .inventory_admin import preview,history
   result=preview(s,req.query);result['history']=history(s)
   for line in result['items']:line['item']=item_view(entities()[line['kindId']])if line['kindId']in entities()else{'id':line['kindId'],'name':'Vật phẩm thiếu định nghĩa #'+str(line['kindId']),'type':'unknown','image':None}
   return result
  if path=='/admin/economy':return self.economy_data(req)
  if path=='/admin/calendar':return {'items':liveops.calendar(s,query_integer(req,'start',0),query_integer(req,'end',0)),'timezone':'Asia/Ho_Chi_Minh'}
  if path=='/admin/gacha':return self.gacha()
  if path=='/admin/giftcodes':return {'items':self.codes()}
  if path=='/admin/audit':return self.audit(req.query.get('action',''),query_integer(req,'limit',40),query_integer(req,'page',1))
  if path=='/admin/api':return {'players':self.raw_players(),'giftcodes':self.codes(),'events':[self.event_view(e)for e in liveops.custom_events(s)if not e.get('deleted')],'gacha':[{'pool':r['pool'],**json.loads(r['data'])}for r in s.db.execute('SELECT pool,data FROM pool_entries')],'audit':self.audit('',40)['items'],'version':liveops.revision(s)}
  raise ValueError('Mục quản trị không tồn tại')
 def player_summary(self,p,online):return {k:p.get(k)for k in('id','name','userName','level','gem','coin','power','actionPoint','skillPoint','ctime','atime','privateGM')}|{'vip':p['vip']['level'],'online':p['id']in online,'roles':len(p['team']['roles']),'items':len(p['bag']['items'])}
 def event_view(self,e):
  w=liveops.window(e);now=time.time();count=self.store.db.execute('SELECT count(*)FROM event_claims WHERE event=?',(e['id'],)).fetchone()[0]+self.store.db.execute('SELECT count(*)FROM event_window_claims WHERE event=?',(e['id'],)).fetchone()[0]
  version=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',('event-revision:'+e['id'],)).fetchone()
  loot=e.get('rewards')or([{'entityId':102,'count':e['gem'],'extra':{}}]if e.get('gem')else[])
  groups=[{'label':'Mốc 1 · nhận một lần mỗi kỳ','items':loot}]+[{'label':f'Mốc {i+2} · {tier["target"]}','items':tier['rewards']}for i,tier in enumerate(e.get('extraTiers',[]))]
  return {**e,'requirement':liveops.requirement(e.get('requirement')),'objectiveLabel':liveops.objective_label(e),'version':version[0]if version else 0,'window':w,'claims':count,'status':'paused'if not e.get('enabled',True)else'active'if w['active']else'scheduled'if w['start']>now or e.get('repeat','none')!='none'and(not e.get('until')or e['until']>now)else'ended','rewards':loot,'rewardGroups':groups}
 def templates(self):
  from .profile import new_profile
  from .activities import refresh,SCORES,BOXES,SELECT
  from .item_actions import description
  p=new_profile(0,0,'Preview','preview');refresh(self.store,p);result=[]
  for key,(title,period)in liveops.TEMPLATES.items():
   cfg=liveops.configured(self.store,key);row=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',('activity:'+key,)).fetchone();dto=p['activity']['map'].get(key,{})
   if key in p['activity']['scorePointInfoMap']:dto=p['activity']['scorePointInfoMap'][key]['activityItem']
   if key=='dream':dto=p['activity']['dream']['activityItem']
   reward_rows=[{'items':description(r['dropListDesc']),'needMap':r.get('needMap',{})}for r in dto.get('rewards',[])if r.get('dropListDesc')]
   if key.startswith('scorePoint'):reward_rows=[]
   if key in liveops.TIER_BASE:reward_rows=reward_rows[:liveops.TIER_BASE[key]]
   if key=='privateSelect':reward_rows=[]
   options=cfg.get('options')
   if key=='privateSpWish'and options is None:options={'costGem':300,'dailyGemLimit':10,'maxLuck':20}
   if key.startswith('scorePoint'):
    if options is None and key in ('scorePoint2','scorePoint3'):
     from .recruit_reference import SCORES as RECRUIT_X7_SCORES,milestones as recruit_milestones
     options={'scores':RECRUIT_X7_SCORES,'boxes':recruit_milestones(key)}
    else:options=copy.deepcopy(options) if options is not None else {'scores':SCORES,'boxes':liveops.star_sign_milestones() if key=='scorePointStarSign' else [description(x)for x in BOXES]}
    if key in ('scorePoint1','scorePoint2','scorePoint3','scorePointStarSign'):
     options['poolCustomized']='pool' in options;options['pool']=liveops.score_pool(self.store,key)
     from .recruit_reference import ranking as recruit_reference_ranking
     options.setdefault('ranking',recruit_reference_ranking(key))
   if key=='privateSelect'and options is None:options={'choices':[description(x)for x in SELECT]}
   if key=='dream':
    from .dream_rotation import config as dream_rotation_config,default_board as dream_default_board,previous_banner as dream_previous_banner
    if options is None:options={'tiles':[description(x)for x in('333x1','50670x10','50680x10','50320x10')],'lap':description('93x100'),'linkDiceShop':True,'linkRuins':True,'linkRecruitTickets':True}
    options.setdefault('linkRecruitTickets',True)
    if options.get('boardMapVersion',0)<4:
     options['board']=dream_default_board();options['boardMapVersion']=4
    options['rotation']=dream_rotation_config(self.store);options['rotation']['sourceBanner']=dream_previous_banner(self.store)
   groups=[{'label':f'Mốc {i+1}','items':r['items']}for i,r in enumerate(reward_rows)]
   if key in ('scorePoint1','scorePoint2','scorePoint3','scorePointStarSign'):groups.extend({'label':f'Chiêu mộ · ô {i+1}','items':[r]}for i,r in enumerate(options.get('pool',[])))
   for field,label in (('boxes','Rương mốc'),('choices','Lựa chọn'),('tiles','Nhóm ô')):
    groups.extend({'label':f'{label} {i+1}','items':items}for i,items in enumerate((options or {}).get(field,[])))
   if (options or {}).get('lap'):groups.append({'label':'Qua một vòng','items':options['lap']})
   for pos,items in (options or {}).get('board',{}).items():
    if items!='event':groups.append({'label':'Ô '+pos,'items':items})
   if key.startswith('dial:'):
    groups=[{'label':f'Ô quay {i+1}','items':[{'entityId':kind,'count':count,'extra':{}}]}for i,(kind,count,weight)in enumerate(liveops.prizes(self.store,key.split(':',1)[1]))]
   result.append({'id':key,'title':title,'period':period,'enabled':cfg.get('enabled',True),'open':liveops.is_open(self.store,key),'description':cfg.get('description',''),'schedule':{k:cfg[k]for k in('start','end','repeat','until')}if'start'in cfg else None,'version':row[0]if row else 0,'rewards':reward_rows,'extraTiers':cfg.get('extraTiers',[]),'canAddTiers':key in liveops.TIER_BASE,'canEditThresholds':key in liveops.EDITABLE_THRESHOLDS,'showIcon':cfg.get('showIcon',True),'iconOrder':cfg.get('iconOrder',100),'iconImage':cfg.get('iconImage',''),'rewardGroups':groups,'options':options,'clientVisibility':'Nút điểm danh có thể vẫn hiện; server chặn nhận khi tắt. Quà điểm danh gốc chưa chỉnh được tại đây' if key=='signIn' else 'Nút vòng quay có thể còn hiện trên client cũ; server chặn lượt quay khi đóng'if key.startswith('dial:')else'Theo thời gian và dữ liệu activity của game'})
  return result
 def sp_data(self):
  from . import sp_events
  cfg=sp_events.config(self.store);row=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',(sp_events.KEY,)).fetchone()
  roles=sp_events.role_catalog()
  for r in roles:r['item']=item_view(entities()[r['roleId']]);r['ticket']=item_view(entities()[r['ticketId']]);r['title']=item_view(entities()[r['titleId']]) if r['titleId'] else None;r['soul']=item_view(entities()[r['soulId']]) if r['soulId'] else None
  return {'spBanners':[{**b,'settlement':liveops.record(self.store,'sp-settled:'+b['id'])}for b in cfg['banners']],'spVersion':row[0]if row else 0,'spRoles':roles,'spDefaults':sp_events.defaults(),'spCalendarSource':'private-server-rule','spScheduleSources':{'eng':{'source':'eng-client','count':len(roles),'orderSource':'classId-catalog-order-not-release-order','calendarVerified':False},'x7':{'source':'longzhidao-client','calendarVerified':False,'reference':'https://www.x7sy.com/game/app/17327'}}}
 def economy_data(self,req):
  from . import economy
  from .profile import table
  from .item_actions import description
  from .rules import constants
  s=self.store;raw_kind=req.query.get('shop',1)
  try:kind=int(raw_kind)
  except (TypeError,ValueError):kind=1
  kind=integer(kind,'Shop',1,14);cfg=economy.shop_settings(s,kind);edits=cfg['rows'];stock=[]
  names=['Thường','Đấu trường','Viễn chinh','VIP','Đấu trường 3v3','Bang','Luyện tập','Bảo vật','Lục đạo','Tàu','Trái cây','Đảo','Đấu trường đỉnh cao','Cung mệnh']
  for r in table('shop'):
   if r['type']!=kind:continue
   row={**economy.base_shop_row(r),**edits.get(str(r['kindId']),{})};row.update(item=item_view(entities()[row['entityId']]),currency=item_view(entities()[row['requireEntityId']]),enabled=row.get('enabled',True),isUnlimit=bool(row['isUnlimit']));stock.append(row)
  offers=[]
  for ident,row in economy.goods(s).items():offers.append({**row,'id':ident,'loot':description(row['rewards']),'open':economy.active(row)})
  swaps=[]
  for name,cfgx in economy.exchanges(s).items():
   rows=[]
   for row in cfgx['list']:rows.append({**row,'rewards':description(row['getDesc'])if name in ('exchange2','privateTicketExchange','privateResourceExchange')else[{'entityId':row['entityId'],'count':row['count'],'extra':row['extra']}],'costs':description(row['needDesc'])if name in ('exchange2','privateTicketExchange','privateResourceExchange')else[]})
   swaps.append({**cfgx,'id':name,'rows':rows,'open':economy.active(cfgx)})
  from . import offer_shops
  from .offer_reference import presets as offer_presets
  pack_row=s.db.execute('SELECT version FROM ops_records WHERE key=?',('activity:privatePackIcon',)).fetchone()
  pack_icon={**liveops.record(s,'activity:privatePackIcon'),'version':pack_row[0] if pack_row else 0}
  from .auto_bot_pvp import settings as bot_settings
  return {'packIcon':pack_icon,'offerPresets':offer_presets(),'offerShops':offer_shops.config(s)['shops'],'offerShopsVersion':offer_shops.version(s),'shops':[{'id':i+1,'name':name}for i,name in enumerate(names)],'shopType':kind,'shopRows':stock,'shopHours':cfg['hours'],'shopVersion':economy.version(s,'shop:'+str(kind)),'shopRefreshCosts':constants('server.SHOP.CONSTS.REFRESH_COST_MONEY_MAP').get(str(kind),[0,50,100,100,200]),'shopSource':'eng-client','offers':offers,'goodsVersion':economy.version(s,'goods'),'exchanges':swaps,'exchangeVersion':economy.version(s,'exchanges'),'rewardSettings':economy.reward_settings(s),'rewardVersion':economy.version(s,'rewards'),'pvpBotSettings':bot_settings(s),'dailyActiveRewards':economy.daily_active_rewards(s),'dailyActiveVersion':economy.version(s,'dailyActiveRewards'),'rewardSource':'private-server-rule','offerSource':'private-server-rule','expeditionFinals':{'normal':13,'six':12}}
 def codes(self):
  rows=[]
  for r in self.store.db.execute('SELECT *FROM giftcodes ORDER BY rowid DESC'):
   cfg=liveops.record(self.store,'giftcode:'+r['code']);uses=self.store.db.execute('SELECT count(*)FROM redemptions WHERE code=?',(r['code'],)).fetchone()[0];rows.append({**dict(r),'used':uses,'enabled':cfg.get('enabled',True),'rewards':cfg.get('rewards',[]),'passDays':cfg.get('passDays',0),'status':'paused'if not cfg.get('enabled',True)else'expired'if r['expires']<=time.time()else'exhausted'if uses>=r['max_uses']else'active'})
  return rows
 def audit(self,action,limit=40,page=1):
  limit=min(100,max(1,limit));page=max(1,page);where=' WHERE action=?'if action else'';args=(action,)if action else();total=self.store.db.execute('SELECT count(*)FROM audit'+where,args).fetchone()[0];rows=[dict(r)for r in self.store.db.execute('SELECT *FROM audit'+where+' ORDER BY id DESC LIMIT ? OFFSET ?',(*args,limit,(page-1)*limit))]
  for r in rows:
   try:r['parsed']=json.loads(r['detail'])
   except ValueError:r['parsed']={}
  return {'items':rows,'total':total,'page':page,'pages':max(1,math.ceil(total/limit)),'actions':[r[0]for r in self.store.db.execute('SELECT DISTINCT action FROM audit ORDER BY action')]}
 def wheels(self):
  from .activities import DIAL_COST
  result=[]
  for kind in [None,*DIAL_COST]:
   key='wheel-prizes'+(':'+kind if kind else'');row=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',(key,)).fetchone()
   result.append({'type':kind or'','name':liveops.TEMPLATES['dial:'+kind][0]if kind else'Bảng chung / quay điểm','version':row[0]if row else 0,'currency':item_view(entities()[DIAL_COST[kind]])if kind else None,'custom':row is not None,'entries':[{'entityId':k,'count':n,'weight':w,'item':item_view(entities()[k])}for k,n,w in liveops.prizes(self.store,kind)]})
  return result
 def gacha(self):
  from .gameplay import rows,pool_role_ids
  from . import gacha_rotation
  result=[]
  for pool,name in((102,'Rồng Thần · vé thường'),(202,'Rồng Thần · cao cấp I'),(203,'Rồng Thần · cao cấp II'),(204,'Rồng Thần · cao cấp III')):
   stored=gacha_rotation.base_entries(self.store,pool)
   custom=stored if pool==102 else [r for r in stored if entities().get(r['entityId'],{}).get('type')=='role']
   total=sum(r['weight']for r in custom)
   view=[{**r,'item':item_view(entities()[r['entityId']]),'probability':r['weight']/total}for r in custom]if total else []
   source=[r for r in rows('drop')if r['classId']==pool]
   effective=gacha_rotation.entries(self.store,pool);heroes=[item_view(entities()[id]) for id in pool_role_ids(pool,effective) if id in entities()]
   base_heroes=custom if custom else gacha_rotation.default_advanced(pool) if pool in(202,203,204) else []
   if pool in(202,203,204) and not custom:
    common=(107504,104004,104104,104504,104604,104704,104804,104904,105004)
    defaults={r['entityId']:r for r in base_heroes}
    specific=[r['entityId']for r in base_heroes if r['entityId']not in common]
    base_heroes=[defaults.get(kind,{'entityId':kind,'count':1,'weight':5,'extra':{'star':3}})for kind in (*common,*specific)]
   editable=[{**r,'item':item_view(entities()[r['entityId']])}for r in base_heroes if entities().get(r['entityId'],{}).get('type')=='role']
   cfg=gacha_rotation.config(self.store,pool);rotation=gacha_rotation.state(self.store,pool);version=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',('gacha-rotation:'+str(pool),)).fetchone()
   pool_version=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',('pool-revision:'+str(pool),)).fetchone()
   result.append({'id':pool,'name':name,'custom':bool(custom),'entries':view,'sourceRows':source,'totalWeight':total,'heroes':heroes,'editableHeroes':editable,'poolVersion':pool_version[0] if pool_version else 0,'rotation':{**cfg,**rotation,'version':version[0] if version else 0}})
  from . import summon_wish,wish_rotation
  wish=summon_wish.config(self.store);rolemap=summon_wish.role_map();row=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',(summon_wish.KEY,)).fetchone();wish['version']=row[0] if row else 0
  rotate=wish_rotation.config(self.store);status=wish_rotation.state(self.store);row=self.store.db.execute('SELECT version FROM ops_records WHERE key=?',(wish_rotation.KEY,)).fetchone();rotate['version']=row[0] if row else 0
  rotate['heroes']=[{'entityId':rolemap[x],'count':1,'extra':{'star':3},'item':item_view(entities()[rolemap[x]])}for x in rotate['classes']]
  return {'gachaSource':{'source':'longzhidao-client','gameId':17327,'matchesEngDropTable':True,'onlineRatesVerified':False},'pools':result,'summonWish':{**wish,'heroes':[{'entityId':rolemap[x],'count':1,'extra':{'star':3},'item':item_view(entities()[rolemap[x]])} for x in wish['classes']]},'wishRotation':{**rotate,**status},'wheelPrizes':[{'entityId':k,'count':n,'weight':w,'item':item_view(entities()[k])}for k,n,w in liveops.prizes(self.store)],'wheels':self.wheels()}
 async def post(self,req):
  self.auth(req)
  try:
   body=await req.json();before=self.snapshots()
   with self.store.transaction():
    self.mutate(body);action=str(body.get('action'));self.store.audit(action if action in('giftcode','grant','set_gm','gacha_reset','gacha_entry','event')else'admin_'+action,body)
   if action in('wish_rotation_save','gacha_rotation_save','gacha_entry','gacha_remove','gacha_reset','gacha_hero_pools_save','summon_wish_save','event','event_save','event_toggle','event_delete','activity_config','wheel_toggle','sp_banner_save','sp_schedule_create','sp_apply_x7','sp_apply_full','sp_credit','economy_save','offer_shop_save','offer_prices_apply_x7','sp_prices_apply_x7','pack_icon_config','inventory_recall','inventory_restore','progress_control','wheel_prizes','grant','grant_items','grant_box_preset','player_update','set_gm','send_mail'):self.sync(before)
   return web.json_response({'ok':True,'version':liveops.revision(self.store)})
  except (ValueError,KeyError,TypeError,sqlite3.IntegrityError)as e:return web.json_response({'error':str(e)if isinstance(e,ValueError)else'Dữ liệu không hợp lệ hoặc mã đã tồn tại'},status=409 if'cửa sổ khác'in str(e)else 400)
 def mutate(self,b):
  s=self.store;a=b.get('action')
  if a=='gacha_hero_pools_save':
   from . import gacha_rotation
   pools=b.get('pools');versions=b.get('versions',{})
   if not isinstance(pools,dict) or set(pools)!={'202','203','204'} or not isinstance(versions,dict):raise ValueError('Cần cấu hình đủ ba pool tướng')
   catalog=entities()
   for pool_key in ('202','203','204'):
    pool=int(pool_key);ids=pools[pool_key]
    if not isinstance(ids,list) or not 1<=len(ids)<=30 or any(type(i)is not int or catalog.get(i,{}).get('type')!='role' for i in ids) or len(set(ids))!=len(ids):raise ValueError('Mỗi pool cần 1–30 tướng khác nhau')
    rotation=gacha_rotation.config(s,pool)
    if rotation['enabled'] and (not ids or rotation['slot']!=ids[0]):raise ValueError('Tướng đầu tiên của pool phải trùng với ô xoay đang bật ở pool '+pool_key)
    if rotation['enabled'] and set(ids[1:]).intersection(r['entityId'] for r in rotation['candidates']):raise ValueError('Tướng đang xoay không được thêm vào các ô cố định của pool '+pool_key)
    old={r['entityId']:r for r in gacha_rotation.base_entries(s,pool)}
    if not old:old={r['entityId']:r for r in gacha_rotation.default_advanced(pool)}
    fallback={r['entityId']:r for r in gacha_rotation.default_advanced(pool)}
    rows=[]
    for kind in ids:
     prior=old.get(kind) or fallback.get(kind) or {'count':1,'weight':5,'extra':{'star':3}}
     rows.append({'entityId':kind,'count':1,'weight':prior.get('weight',1),'extra':prior.get('extra',{'star':3})})
    liveops.put(s,'pool-revision:'+pool_key,{'updated':int(time.time()),'heroes':ids},versions.get(pool_key))
    s.db.execute('DELETE FROM pool_entries WHERE pool=?',(pool,))
    for row in rows:s.db.execute('INSERT INTO pool_entries VALUES(?,?,?)',(pool,row['entityId'],json.dumps(row,ensure_ascii=False)))
   return
  if a=='gacha_rotation_save':
   from . import gacha_rotation
   pool,cfg=gacha_rotation.validate(s,b);liveops.put(s,'gacha-rotation:'+str(pool),cfg,b.get('version'));return
  if a=='summon_wish_save':
   from . import summon_wish,wish_rotation
   from .gameplay import rows
   by_kind={r['kindId']:r['classId'] for r in rows('role')}
   ids=b.get('heroes',[])
   if not isinstance(ids,list) or any(type(i)is not int or i not in by_kind for i in ids):raise ValueError('Cần chọn tướng hợp lệ')
   data=summon_wish.validate({**b,'classes':[by_kind[i] for i in ids]});rotation=wish_rotation.config(s)
   if rotation['enabled'] and not data['classes']:raise ValueError('Cần ít nhất một tướng Cầu Nguyện cố định khi bật lịch xoay')
   liveops.put(s,summon_wish.KEY,data,b.get('version'));return
  if a=='wish_rotation_save':
   from . import summon_wish,wish_rotation
   from .gameplay import rows
   by_kind={r['kindId']:r['classId'] for r in rows('role')};ids=b.get('heroes',[])
   if not isinstance(ids,list) or any(type(i)is not int or i not in by_kind for i in ids):raise ValueError('Cần chọn tướng hợp lệ')
   data={**b,'classes':[by_kind[i] for i in ids]};liveops.put(s,wish_rotation.KEY,wish_rotation.validate(s,data),b.get('version'));return
  if a in('event','event_save'):
   data=dict(b)
   if 'iconImage' in data:
    from .event_icons import validate
    data['iconImage']=validate(s,data['iconImage'])
   for k in('start','end','gem'):
    if k in data:data[k]=int(data[k])
   old=s.db.execute('SELECT data FROM events WHERE id=?',(str(b.get('id','')),)).fetchone();event=liveops.event_save(data,json.loads(old[0])if old else None)
   previous=json.loads(old[0])if old else None
   metric_changed=previous and liveops.requirement(previous.get('requirement'))['metric']!=event['requirement']['metric']
   if previous and(previous.get('repeat','none')!=event['repeat']or metric_changed):
    claimed=s.db.execute('SELECT count(*)FROM event_claims WHERE event=?',(event['id'],)).fetchone()[0]+s.db.execute('SELECT count(*)FROM event_window_claims WHERE event=?',(event['id'],)).fetchone()[0]+s.db.execute('SELECT count(*) FROM event_tier_claims WHERE event=?',(event['id'],)).fetchone()[0]
    if claimed:raise ValueError('Sự kiện đã có lượt nhận. Tạo ID mới nếu muốn đổi chu kỳ hoặc loại điều kiện.')
   if previous and len(event['extraTiers'])<len(previous.get('extraTiers',[])) and s.db.execute('SELECT 1 FROM event_tier_claims WHERE event=? AND idx>? LIMIT 1',(event['id'],len(event['extraTiers']))).fetchone():raise ValueError('Không thể xóa mốc đã có người nhận; giữ lại để bảo toàn lịch sử')
   s.db.execute('INSERT INTO events VALUES(?,?) ON CONFLICT(id)DO UPDATE SET data=excluded.data',(event['id'],json.dumps(event,ensure_ascii=False)));liveops.put(s,'event-revision:'+event['id'],{'updated':int(time.time())},b.get('version'));return
  if a in('event_toggle','event_delete'):
   row=s.db.execute('SELECT data FROM events WHERE id=?',(b['id'],)).fetchone()
   if not row:raise ValueError('Sự kiện không tồn tại')
   e=json.loads(row[0]);e['enabled']=False if a=='event_delete'else b['enabled']
   if type(e['enabled'])is not bool:raise ValueError('Trạng thái không hợp lệ')
   if a=='event_delete':e['deleted']=True
   s.db.execute('UPDATE events SET data=?WHERE id=?',(json.dumps(e,ensure_ascii=False),b['id']));liveops.put(s,'event-revision:'+b['id'],{'updated':int(time.time())});return
  if a=='sp_banner_save':
   from .sp_events import save
   save(s,b);return
  if a=='sp_apply_full':
   from .sp_events import apply_full_reference_to_saved
   apply_full_reference_to_saved(s,b);return
  if a=='sp_apply_x7':
   from .sp_events import apply_reference_to_saved
   apply_reference_to_saved(s,b);return
  if a=='sp_schedule_create':
   from .sp_events import create_schedule
   create_schedule(s,b);return
  if a=='progress_control':
   from .progress_admin import change
   change(s,b);return
  if a=='inventory_recall':
   from .inventory_admin import recall
   recall(s,b);return
  if a=='inventory_restore':
   from .inventory_admin import restore
   restore(s,b);return
  if a=='pack_icon_config':
   from .event_icons import validate
   show=b.get('showIcon',True)
   if type(show)is not bool:raise ValueError('Trạng thái icon không hợp lệ')
   liveops.put(s,'activity:privatePackIcon',{'showIcon':show,'iconOrder':integer(b.get('iconOrder',100),'Thứ tự icon',0,9999),'iconImage':validate(s,b.get('iconImage',''))},b.get('version'));return
  if a=='offer_prices_apply_x7':
   from .offer_shops import apply_reference_prices
   apply_reference_prices(s,b);return
  if a=='sp_prices_apply_x7':
   from .sp_events import apply_reference_prices
   apply_reference_prices(s,b);return
  if a=='offer_shop_save':
   from .offer_shops import save
   save(s,b);return
  if a=='economy_save':
   from .economy import save
   save(s,b);return
  if a=='pvp_bots_save':
   from .auto_bot_pvp import save_settings
   save_settings(s,b);return
  if a=='sp_credit':
   from . import sp_events
   row=s.db.execute('SELECT account FROM players WHERE id=?',(integer(b.get('player'),'Nhân vật',1),)).fetchone()
   if not row:raise ValueError('Không có người chơi')
   p=s.player(row[0]);banner=sp_events.current(s)
   if not banner:raise ValueError('Không có banner đang mở')
   sp_events.state(p,banner)['credit']+=integer(b.get('amount'),'Điểm nạp riêng',1,10**9)
   from .activities import refresh
   refresh(s,p);s.save(p);return
  if a=='wheel_toggle':
   from .activities import DIAL_COST
   kind=b.get('type');enabled=b.get('enabled')
   if kind not in DIAL_COST or type(enabled)is not bool:raise ValueError('Vòng quay hoặc trạng thái không hợp lệ')
   cfg=liveops.configured(s,'dial:'+kind);cfg['enabled']=enabled
   liveops.put(s,'activity:dial:'+kind,cfg,b.get('version'));return
  if a=='activity_config':
   cfg=liveops.validate_activity(b['id'],b)
   from .event_icons import validate
   cfg['iconImage']=validate(s,b.get('iconImage',liveops.configured(s,b['id']).get('iconImage','')))
   if 'showIcon' not in b:cfg['showIcon']=liveops.configured(s,b['id']).get('showIcon',True)
   if 'iconOrder' not in b:cfg['iconOrder']=liveops.configured(s,b['id']).get('iconOrder',100)
   if b['id'] in ('scorePoint1','scorePoint2','scorePoint3') and 'options' in cfg and 'pool' not in cfg['options']:
    previous=liveops.configured(s,b['id']).get('options',{}).get('pool')
    if previous:cfg['options']['pool']=previous
   if b['id'] in ('scorePoint1','scorePoint2','scorePoint3') and 'options' in cfg and 'ranking' not in cfg['options']:
    previous=liveops.configured(s,b['id']).get('options',{}).get('ranking',[])
    cfg['options']['ranking']=previous
   if 'rewards'in cfg:
    template=next(t for t in self.templates()if t['id']==b['id'])
    if len(cfg['rewards'])!=len(template['rewards']):raise ValueError('Cần giữ đúng số mốc thưởng của client')
   if 'extraTiers' in cfg:
    base=liveops.TIER_BASE[b['id']];current=liveops.configured(s,b['id']).get('extraTiers',[])
    template=next(t for t in self.templates() if t['id']==b['id'])
    keys=set(template['rewards'][0]['needMap'])
    if any(set(t['needMap'])!=keys for t in cfg['extraTiers']):raise ValueError('Điều kiện mốc phải đúng các chỉ số của sự kiện')
    if len(cfg['extraTiers'])<len(current) and s.db.execute('SELECT 1 FROM activity_claims WHERE name=? AND idx>=? LIMIT 1',(b['id'],base+len(cfg['extraTiers']))).fetchone():raise ValueError('Không thể xóa mốc đã có người nhận; giữ lại để bảo toàn lịch sử')
   liveops.put(s,'activity:'+b['id'],cfg,b.get('version'))
   if b['id'] in ('scorePoint1','scorePoint2','scorePoint3') and 'options' in cfg:
    from .activities import periods
    from .recruit_ranking import interval
    _,_,_,_,ws,we=periods();period,end,_=interval(s,b['id'],ws,we)
    s.db.execute('UPDATE recruit_periods SET ranking=?,end=? WHERE name=? AND period=? AND settled=0 AND end>?',(json.dumps(cfg['options'].get('ranking',[]),ensure_ascii=False),end,b['id'],period,int(time.time())))
   return
  if a=='wheel_prizes':
   from .activities import DIAL_COST
   kind=b.get('type')or None
   if kind is not None and(not isinstance(kind,str)or kind not in DIAL_COST):raise ValueError('Loại vòng quay không hợp lệ')
   liveops.put(s,'wheel-prizes'+(':'+kind if kind else''),liveops.validate_prizes(b['entries']),b.get('version'));return
  if a in('giftcode','giftcode_save'):
   code=str(b['code']).strip();gem=int(b.get('gem',0));uses=int(b.get('max_uses',100));expires=int(b.get('expires',time.time()+30*86400));loot=liveops.rewards(b.get('rewards',[]),True);enabled=b.get('enabled',True)
   old_cfg=liveops.record(s,'giftcode:'+code);pass_days=integer(b.get('passDays',old_cfg.get('passDays',0)),'Số ngày pass',0,3650)
   if a=='giftcode_save'and gem==0 and not loot and not pass_days:raise ValueError('Giftcode cần gem, vật phẩm hoặc pass')
   if not code or len(code)>64 or any(ord(c)<32 for c in code)or not 0<=gem<=10**9 or uses<1 or expires<0 or type(enabled)is not bool:raise ValueError('Giftcode không hợp lệ')
   old=s.db.execute('SELECT code FROM giftcodes WHERE code=?',(code,)).fetchone()
   if a=='giftcode'and old:raise ValueError('Mã đã tồn tại')
   used=s.db.execute('SELECT count(*)FROM redemptions WHERE code=?',(code,)).fetchone()[0]
   integer(uses,'Giới hạn lượt',1,10**9);integer(expires,'Hạn dùng',1,4102444800)
   if uses<used:raise ValueError('Giới hạn mới nhỏ hơn số lượt đã dùng')
   s.db.execute('INSERT INTO giftcodes VALUES(?,?,?,?)ON CONFLICT(code)DO UPDATE SET gem=excluded.gem,expires=excluded.expires,max_uses=excluded.max_uses',(code,gem,expires,uses));liveops.put(s,'giftcode:'+code,{'enabled':enabled,'rewards':loot,'passDays':pass_days});return
  if a=='giftcode_toggle':
   cfg=liveops.record(s,'giftcode:'+b['code']);cfg['enabled']=b['enabled']
   if type(cfg['enabled'])is not bool:raise ValueError('Trạng thái không hợp lệ')
   if not s.db.execute('SELECT 1 FROM giftcodes WHERE code=?',(b['code'],)).fetchone():raise ValueError('Mã không tồn tại')
   liveops.put(s,'giftcode:'+b['code'],cfg);return
  if a in('gacha_entry','gacha_reset','gacha_remove'):
   from .gameplay import validate_pool_entry
   from . import gacha_rotation
   pool=int(b['pool'])
   if pool not in(102,202,203,204):raise ValueError('Pool không hợp lệ')
   rotation=gacha_rotation.config(s,pool)
   if rotation['enabled'] and (a=='gacha_reset' or a=='gacha_remove' and int(b['entity'])==rotation['slot']):raise ValueError('Hãy tắt lịch xoay trước khi xóa ô xoay hoặc đặt lại pool')
   if rotation['enabled'] and a=='gacha_entry' and int(b['entity'])!=rotation['slot'] and int(b['entity']) in [r['entityId'] for r in rotation['candidates']]:raise ValueError('Tướng này đã nằm trong danh sách ô xoay')
   if a=='gacha_reset':s.db.execute('DELETE FROM pool_entries WHERE pool=?',(pool,))
   elif a=='gacha_remove':s.db.execute('DELETE FROM pool_entries WHERE pool=?AND entity=?',(pool,int(b['entity'])))
   else:
    pool,r=validate_pool_entry(b);s.db.execute('INSERT INTO pool_entries VALUES(?,?,?)ON CONFLICT(pool,entity)DO UPDATE SET data=excluded.data',(pool,r['entityId'],json.dumps(r)))
   revision=liveops.record(s,'pool-revision:'+str(pool),{});revision['updated']=int(time.time());liveops.put(s,'pool-revision:'+str(pool),revision);return
  if a in('grant','grant_items','grant_box_preset','player_update','set_gm','send_mail'):
   if a=='send_mail'and b.get('all'):ids=[r[0]for r in s.db.execute('SELECT id FROM players')]
   else:ids=[int(b['player'])]
   if len(ids)>1000:raise ValueError('Gửi tối đa 1.000 người chơi mỗi đợt')
   loot=liveops.rewards(b.get('rewards',[]))if a in('grant_items','send_mail')else[]
   for pid in ids:
    row=s.db.execute('SELECT account FROM players WHERE id=?',(pid,)).fetchone()
    if not row:raise ValueError('Không tìm thấy người chơi')
    p=s.player(row[0])
    if a=='grant':p['gem']+=integer(int(b['gem']),'Gem',1)
    elif a=='set_gm':
     if type(b.get('enabled'))is not bool:raise ValueError('Quyền GM không hợp lệ')
     p['privateGM']=b['enabled']
    elif a=='grant_box_preset':
     from .box_presets import grant as grant_preset
     grant_preset(p,b.get('preset'),b.get('count'),s)
    elif a=='grant_items':
     from .adventure import grant
     grant(p,loot)
    elif a=='player_update':
     values=b.get('values',{});expected=b.get('expected',{})
     if not isinstance(expected,dict):raise ValueError('Dữ liệu đối chiếu không hợp lệ')
     if any((p['vip']['level']if k=='vipLevel'else p.get(k))!=v for k,v in expected.items()):raise ValueError('Dữ liệu đã được sửa ở cửa sổ khác. Làm mới rồi thử lại.')
     from .gm_controls import set_player
     set_player(p,values)
    else:
     title=str(b.get('title','')).strip();body=str(b.get('body','')).strip()
     if not title or len(title)>100 or len(body)>2000 or len(p['extra']['mails'])>=200:raise ValueError('Tiêu đề/nội dung không hợp lệ hoặc hộp thư đã đầy')
     mail={'_id':secrets.token_hex(12),'senderId':0,'senderName':'Hệ thống','title':title,'body':body,'status':1,'isSys':True,'dropList':loot,'ctime':int(time.time()*1000)};p['extra']['mails'].append(mail);s.notify(p['userId'],'onNewMail',{'mail':mail})
    s.save(p)
   return
  raise ValueError('Thao tác chưa được hỗ trợ')
