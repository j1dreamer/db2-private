"""Validated live operations shared by administration and the actual game RPCs."""
import copy,datetime,json,re,time
from .state import integer
ZONE=datetime.timezone(datetime.timedelta(hours=7))
EVENT_METRICS={'none':'Quà theo lịch','gem_spent':'Tiêu Gem','adventure_wins':'Vượt màn thắng (gồm quét màn)','summon_draws':'Quay thường / cao cấp','endless_floor':'Tầng Xà Đạo cao nhất đã vượt','combat_power':'Tổng lực chiến hiện tại','player_level':'Cấp nhân vật hiện tại','vip_level':'Cấp VIP hiện tại','expedition_floor':'Cửa Viễn Chinh cao nhất từng nhận','six_expedition_floor':'Cửa Viễn Chinh Lục Đạo cao nhất từng nhận'}
EVENT_METRICS['voucher_spent']='Vé nạp đã dùng mua gói'
SNAPSHOT_METRICS={'endless_floor':('endless','topPassId'),'combat_power':('power',),'player_level':('level',),'vip_level':('vip','level'),'expedition_floor':('expedition','prePassId'),'six_expedition_floor':('expedition','preSixPassId')}
MAX_EVENT_TARGET=10**12

def requirement(value):
 if value is None:return {'metric':'none','target':0}
 if not isinstance(value,dict)or value.get('metric')not in EVENT_METRICS:raise ValueError('Điều kiện sự kiện không hợp lệ')
 metric=value['metric']
 return {'metric':metric,'target':integer(value.get('target'),'Mốc nhận quà',1,MAX_EVENT_TARGET)if metric!='none'else 0}

def event_progress(store,p,item,now=None):
 goal=requirement(item.get('requirement'))
 if goal['metric']=='none':return 0
 if goal['metric'] in SNAPSHOT_METRICS:
  value=p
  for key in SNAPSHOT_METRICS[goal['metric']]:value=value.get(key,0) if isinstance(value,dict) else 0
  return max(0,value) if type(value) is int else 0
 now=time.time()if now is None else now;w=window(item,now)
 if store is None:return 0
 return store.db.execute('SELECT coalesce(sum(amount),0)FROM event_metrics WHERE player=?AND metric=?AND created>=?AND created<?AND created<=?',(p['id'],goal['metric'],w['start'],w['end'],now)).fetchone()[0]

def objective_label(item):
 goal=requirement(item.get('requirement'))
 return EVENT_METRICS[goal['metric']]+(' · mốc '+format(goal['target'],',').replace(',','.')if goal['metric']!='none'else'')

def display_text(value,fallback=''):
 text=str(value or '').strip()
 if not text or text.lower() in ('undefined','null','none','nan'):return fallback
 return text

def progress_events(store,p):
 return {e['id']:p['activity']['map'][e['id']]for e in custom_events(store)if not e.get('deleted')and requirement(e.get('requirement'))['metric']!='none'and e['id']in p['activity']['map']}
TEMPLATES={
 'signIn':('Điểm danh hằng ngày · lịch gốc','daily'),
 'saveGemUpgradeLevel':('Gửi gem · thưởng lên cấp','lifetime'),
 'saveGemUpgradeLevelFree':('Quà gửi gem hằng ngày','daily'),
 'task_active':('Nhiệm vụ năng động','daily'),
 'privateLogin':('Đăng nhập 7 ngày','weekly'),
 'buyCard7day':('Quà thẻ Gem riêng','daily'),
 'upgradeVip':('Quà cấp VIP','lifetime'),
 'privateSelect':('Quà tự chọn','lifetime'),
 'endless_reward':('Quà nhận định kỳ','daily'),
 'dreamRollQuest':('Nhiệm vụ xúc xắc','weekly'),
 'privateSpWish':('Điều ước SP','weekly'),
 'scorePoint1':('Chiêu mộ Frieza','weekly'),
 'scorePoint2':('Chiêu mộ Black Goku','weekly'),
 'scorePoint3':('Chiêu mộ Goku Siêu Saiyan','weekly'),
 'scorePointStarSign':('Tích điểm cung mệnh','weekly'),
 'dream':('Bàn cờ mộng ước','weekly'),
 **{'dial:'+x:(label,'weekly')for x,label in [('luck','Vòng quay may mắn'),('vip','Vòng quay VIP'),('svip','Vòng quay SVIP'),('shen','Vòng quay thần'),('pay','Vòng quay đặc biệt')]}}

# These activity panels use dynamic reward lists and the normal indexed claim path.
TIER_BASE={'saveGemUpgradeLevel':2,'saveGemUpgradeLevelFree':1,'upgradeVip':16,'dreamRollQuest':3}
EDITABLE_THRESHOLDS={'saveGemUpgradeLevel':{'saveGemUpgradeLevelSaveGem','playerLevel'},'saveGemUpgradeLevelFree':{'saveGemUpgradeLevelCount'},'upgradeVip':{'vipLevel'},'dreamRollQuest':{'dreamRollTimes'},'task_active':{'taskActivePoint'},'privateLogin':{'loginDays2'}}
EDITABLE_COUNTS={**TIER_BASE,'task_active':5,'privateLogin':14}

def record(store,key,default=None):
 if store is None:return copy.deepcopy(default if default is not None else {})
 row=store.db.execute('SELECT data FROM ops_records WHERE key=?',(key,)).fetchone()
 return json.loads(row[0])if row else copy.deepcopy(default if default is not None else {})

def put(store,key,value,expected=None):
 row=store.db.execute('SELECT version FROM ops_records WHERE key=?',(key,)).fetchone();version=row[0]if row else 0
 if expected is not None and expected!=version:raise ValueError('Dữ liệu đã được sửa ở cửa sổ khác. Làm mới rồi thử lại.')
 store.db.execute('INSERT INTO ops_records VALUES(?,?,?,?) ON CONFLICT(key) DO UPDATE SET data=excluded.data,version=excluded.version,updated=excluded.updated',(key,json.dumps(value,ensure_ascii=False),version+1,int(time.time())))
 return version+1

def revision(store):return store.db.execute('SELECT coalesce(sum(version),0) FROM ops_records').fetchone()[0]

def rewards(value,allow_empty=False):
 from .inventory import entity
 if not isinstance(value,list)or len(value)>30 or not value and not allow_empty:raise ValueError('Cần 1–30 vật phẩm thưởng')
 out=[]
 for r in value:
  if not isinstance(r,dict):raise ValueError('Vật phẩm thưởng không hợp lệ')
  kind=integer(r.get('entityId'),'Item ID',1);item=entity(kind);count=integer(r.get('count'),'Số lượng',1,10**12 if item['type']=='money' else 10**6);extra={}
  if item['type']=='role':
   if count!=1:raise ValueError('Mỗi dòng tướng cần số lượng 1')
   extra={'star':integer(r.get('extra',{}).get('star',1),'Sao tướng',1,7)}
  elif kind==351 and r.get('extra',{}).get('id') is not None:
   ident=integer(r['extra']['id'],'Mã rương',1)
   if ident not in (90000010,90000020):raise ValueError('Mẫu rương không hợp lệ')
   extra={'id':ident}
  if r.get('extra',{}).get('expireTime') is not None:
   expiry=integer(r['extra']['expireTime'],'Hạn dùng',1,4102444800000)
   extra['expireTime']=expiry
  out.append({'entityId':kind,'count':count,'extra':extra})
 return out

def desc(items):
 return ','.join(str(r['entityId'])+('_star_'+str(r['extra']['star'])if r.get('extra',{}).get('star')else '_id_'+str(r['extra']['id']) if r.get('entityId')==351 and r.get('extra',{}).get('id') else '')+'x'+str(r['count'])for r in items)

def schedule(value):
 if not isinstance(value,dict):raise ValueError('Lịch không hợp lệ')
 start=integer(value.get('start',0),'Bắt đầu',0,4102444800);end=integer(value.get('end',0),'Kết thúc',0,4102444800)
 repeat=value.get('repeat','none');until=value.get('until',0)
 if repeat not in ('none','daily','weekly'):raise ValueError('Chu kỳ không hợp lệ')
 if end<=start:raise ValueError('Kết thúc phải sau bắt đầu')
 step={'none':0,'daily':86400,'weekly':604800}[repeat]
 if step and end-start>step:raise ValueError('Khoảng chạy dài hơn chu kỳ lặp')
 until=integer(until,'Dừng lặp',0,4102444800)
 if until and until<=start:raise ValueError('Dừng lặp phải sau bắt đầu')
 return {'start':start,'end':end,'repeat':repeat,'until':until}

def window(config,now=None):
 now=time.time()if now is None else now;start=config.get('start',0);end=config.get('end',4102444800);step={'daily':86400,'weekly':604800}.get(config.get('repeat'),0)
 index=max(0,int((now-start)//step))if step else 0;a=start+index*step;b=end+index*step;until=config.get('until',0)
 active=config.get('enabled',True)and not config.get('deleted')and a<=now<b and(not until or now<until)
 date=datetime.datetime.fromtimestamp(a,ZONE)
 period=('D:'+date.date().isoformat())if step==86400 else('W:'+str(date.isocalendar().year)+'-'+str(date.isocalendar().week))if step else'once'
 return {'start':a,'end':min(b,until)if until else b,'period':period,'active':bool(active)}

def configured(store,name):return record(store,'activity:'+name)

def is_open(store,name,now=None):
 cfg=configured(store,name)
 active=cfg.get('enabled',True)and('start'not in cfg or window(cfg,now)['active'])
 if active and name in ('scorePoint2','scorePoint3'):
  options=configured(store,'dream').get('options',{})
  # Dreamland and the two Goku ticket banners share a rotation: when the
  # dice board is open, the Black Goku and Goku SSJ recruit events are hidden.
  # Use is_open so its own feature-banner exclusions and schedule are honored.
  if options.get('linkRecruitTickets',True) and is_open(store,'dream',now):return False
 if active and name=='dream':
  from .dream_rotation import blocked_by_feature_banner
  if blocked_by_feature_banner(store,now):return False
 return active

def require_open(store,name):
 if not is_open(store,name):raise ValueError('Sự kiện đang đóng hoặc ngoài thời gian chạy')

def validate_activity(name,body):
 if name not in TEMPLATES:raise ValueError('Loại sự kiện chưa được hỗ trợ')
 enabled=body.get('enabled',True)
 if type(enabled)is not bool:raise ValueError('Trạng thái không hợp lệ')
 show_icon=body.get('showIcon',True)
 if type(show_icon)is not bool:raise ValueError('Trạng thái icon không hợp lệ')
 out={'enabled':enabled,'showIcon':show_icon,'iconOrder':integer(body.get('iconOrder',100),'Thứ tự icon',0,9999),'description':str(body.get('description',''))[:1000]}
 if body.get('schedule'):out.update(schedule(body['schedule']))
 if 'rewards'in body:
  if name not in TEMPLATES or name in ('privateSpWish','privateSelect','dream','scorePoint1','scorePoint2','scorePoint3','scorePointStarSign')or name.startswith('dial:'):raise ValueError('Loại sự kiện dùng bảng thưởng chuyên biệt')
  rows=body['rewards']
  if not isinstance(rows,list)or len(rows)>32:raise ValueError('Bảng thưởng không hợp lệ')
  out['rewards']=[rewards(r)for r in rows]
 if 'tierNeeds' in body:
  if name not in EDITABLE_THRESHOLDS:raise ValueError('Sự kiện này chưa hỗ trợ chỉnh ngưỡng gốc')
  needs=body['tierNeeds'];keys=EDITABLE_THRESHOLDS[name]
  if not isinstance(needs,list) or len(needs)!=EDITABLE_COUNTS[name]:raise ValueError('Cần giữ đúng số mốc gốc')
  out['tierNeeds']=[]
  for index,row in enumerate(needs):
   expected=keys|({'buyGoods_1'} if name=='privateLogin' and index>=7 else set())
   if not isinstance(row,dict) or set(row)!=expected:raise ValueError('Điều kiện mốc không hợp lệ')
   out['tierNeeds'].append({k:integer(v,'Ngưỡng mốc',0,10**9)for k,v in row.items()})
 if 'extraTiers' in body:
  if name not in TIER_BASE:raise ValueError('Sự kiện này không hỗ trợ thêm mốc')
  tiers=body['extraTiers']
  if not isinstance(tiers,list) or len(tiers)>32-TIER_BASE[name]:raise ValueError('Số mốc không hợp lệ')
  out['extraTiers']=[]
  for tier in tiers:
   if not isinstance(tier,dict) or not isinstance(tier.get('needMap'),dict):raise ValueError('Điều kiện mốc không hợp lệ')
   out['extraTiers'].append({'needMap':{str(k):integer(v,'Điều kiện mốc',0,10**9) for k,v in tier['needMap'].items()},'items':rewards(tier.get('items',[]))})
 if 'options'in body:
  options=body['options']
  if not isinstance(options,dict):raise ValueError('Thiết lập không hợp lệ')
  if name=='privateSpWish':
   out['options']={'costGem':integer(options.get('costGem',300),'Gem mỗi lượt',1,100000),'dailyGemLimit':integer(options.get('dailyGemLimit',10),'Lượt gem/ngày',1,1000),'maxLuck':integer(options.get('maxLuck',20),'Bảo hiểm SP',2,1000)}
  elif name=='privateSelect':
   choices=options.get('choices',[])
   if not isinstance(choices,list)or len(choices)!=3:raise ValueError('Cần đúng 3 lựa chọn quà')
   out['options']={'choices':[rewards(r)for r in choices]}
  elif name in ('scorePoint1','scorePoint2','scorePoint3','scorePointStarSign'):
   scores=options.get('scores',[10,30,50,100,200]);boxes=options.get('boxes',[[{'entityId':120,'count':1}]]*5)
   if not isinstance(scores,list)or not 1<=len(scores)<=10 or sorted(set(scores))!=scores:raise ValueError('Cần 1–10 mốc tăng dần, không trùng')
   for s in scores:integer(s,'Mốc điểm',1,10**6)
   if not isinstance(boxes,list)or len(boxes)!=len(scores):raise ValueError('Mỗi mốc cần một rương thưởng')
   out['options']={'scores':scores,'boxes':[rewards(r,allow_empty=name in ('scorePoint2','scorePoint3'))for r in boxes]}
   if 'ranking' in options:
    if name=='scorePointStarSign':raise ValueError('BXH này không hỗ trợ thưởng chiêu mộ')
    from .recruit_ranking import validate as validate_ranking
    out['options']['ranking']=validate_ranking(options['ranking'])
   if 'pool' in options:
    entries=options['pool']
    if not isinstance(entries,list) or not 1<=len(entries)<=30:raise ValueError('Bảng chiêu mộ cần 1–30 phần thưởng')
    out['options']['pool']=[]
    for row in entries:
     reward=rewards([row])[0];reward['weight']=integer(row.get('weight'),'Trọng số',1,10**9);out['options']['pool'].append(reward)
  elif name=='dream':
   tiles=options.get('tiles',[])
   if not isinstance(tiles,list)or len(tiles)!=4:raise ValueError('Cần 4 nhóm thưởng ô bàn cờ')
   out['options']={'tiles':[rewards(r)for r in tiles],'lap':rewards(options.get('lap',[]))}
   if 'rotation' in options:
    from .dream_rotation import validate as validate_dream_rotation
    out['options']['rotation']=validate_dream_rotation(options['rotation'])
   board_version=options.get('boardMapVersion',4 if options.get('board') else 0)
   if type(board_version)is not int or board_version not in (0,2,3,4):raise ValueError('Phiên bản map Dreamland không hợp lệ')
   out['options']['boardMapVersion']=board_version
   for flag in ('linkDiceShop','linkRuins','linkRecruitTickets'):
    value=options.get(flag,True)
    if type(value) is not bool:raise ValueError('Thiết lập liên kết sự kiện không hợp lệ')
    out['options'][flag]=value
   board=options.get('board',{}) if board_version==4 else {}
   if not isinstance(board,dict)or len(board)>58:raise ValueError('Bàn cờ cần tối đa 58 ô')
   out['options']['board']={}
   for key,value in board.items():
    if not str(key).isdigit()or not 1<=int(key)<=58:raise ValueError('Ô bàn cờ cần từ 1 đến 58')
    out['options']['board'][str(int(key))]='event'if value=='event'else rewards(value)
  else:raise ValueError('Sự kiện này không có thiết lập nâng cao')
 return out

def prizes(store,kind=None):
 from .activities import PRIZES
 from .activities import DIAL_COST
 if kind is not None and(not isinstance(kind,str)or kind not in DIAL_COST):raise ValueError('Loại vòng quay không hợp lệ')
 value=record(store,'wheel-prizes:'+kind)if kind else None
 if not value:value=record(store,'wheel-prizes')
 return [tuple(r)for r in value]if value else PRIZES

def star_sign_milestones():
 return [[{'entityId':kind,'count':count,'extra':{}} for kind,count in rows] for rows in (
  ((61003,5),(61001,500)),((61003,8),(61002,1000)),((61003,10),(61001,1500)),((61003,15),(61002,3000)),((61003,20),(61001,5000),(61002,5000)))]

def score_pool(store,name):
 options=configured(store,name).get('options',{})
 if options.get('pool'):return copy.deepcopy(options['pool'])
 if name=='scorePointStarSign':
  return [{'entityId':kind,'count':count,'extra':{},'weight':weight} for kind,count,weight in ((61001,200,25),(61002,200,25),(61003,2,5),(61013,1,9),(61023,1,9),(61033,1,9),(61043,1,9),(61053,1,9))]
 from .recruit_reference import pool as reference_pool
 reference=reference_pool(name)
 if reference:return reference
 return [{'entityId':kind,'count':count,'extra':{},'weight':weight} for kind,count,weight in prizes(store)]

def validate_prizes(rows):
 if not isinstance(rows,list)or len(rows)!=8:raise ValueError('Client cần đúng 8 ô vòng quay')
 out=[]
 for r in rows:
  reward=rewards([r])[0]
  from .inventory import entity
  if entity(reward['entityId'])['type']=='role':raise ValueError('Vòng quay 8 ô dùng vật phẩm; tướng chỉnh ở gacha/SP')
  out.append([reward['entityId'],reward['count'],integer(r.get('weight'),'Trọng số',1,10**9)])
 return out

def custom_events(store):return []if store is None else [json.loads(r[0])for r in store.db.execute('SELECT data FROM events')]

def apply(store,p):
 now=time.time();maps=p['activity']['map']
 for name in TEMPLATES:
  cfg=configured(store,name)
  target=maps.get(name)
  if name in p['activity'].get('scorePointInfoMap',{}):target=p['activity']['scorePointInfoMap'][name]['activityItem']
  if name=='dream':target=p['activity']['dream']['activityItem']
  if not target:continue
  fallback=display_text(target.get('desc'),TEMPLATES[name][0])
  target['desc']=display_text(cfg.get('description'),fallback)
  if 'start'in cfg:target.update(start_time=cfg['start']*1000,end_time=cfg['end']*1000);w=window(cfg,now);target.update(start_time=w['start']*1000,end_time=w['end']*1000)
  if not is_open(store,name,now):target.update(start_time=0,end_time=1)
  overrides=cfg.get('rewards',[])
  for i,items in enumerate(overrides):
   if i<len(target.get('rewards',[])):target['rewards'][i]['dropListDesc']=desc(items)
  if name in EDITABLE_THRESHOLDS and cfg.get('tierNeeds'):
   for i,need in enumerate(cfg['tierNeeds']):
    current=target['rewards'][i];current['needMap']=need
    if current['status']!=3:current['status']=2 if all(target.get('reachMap',{}).get(k,0)>=v for k,v in need.items()) else 1
  if name in TIER_BASE:
   from .activities import reward
   claimed=p['privateActivities'].get('claims',{}).get(name,{}).get(target.get('privateClaimPeriod'),[])
   for tier in cfg.get('extraTiers',[]):
    i=len(target['rewards']);target['rewards'].append(reward(desc(tier['items']),tier['needMap'],i in claimed,target.get('reachMap',{})))
  options=cfg.get('options',{})
  if name=='privateSpWish':target.update(costGem=options.get('costGem',300),costGemMaxTiems=options.get('dailyGemLimit',10),maxLuck=options.get('maxLuck',20))
  if name in ('scorePoint2','scorePoint3') and 'ranking' not in options:
   from .recruit_reference import ranking as default_recruit_ranking
   target['rewards']=[{'rankBegin':r['rankBegin'],'rankEnd':r['rankEnd'],'limit':r['limit'],'dropListDesc':desc(r['rewards'])} for r in default_recruit_ranking(name)]
  if name.startswith('scorePoint')and options:
   target.update(needScoresDesc=json.dumps(options['scores']),boxDropListDescs=[desc(r)for r in options['boxes']])
   if 'ranking' in options:target['rewards']=[{'rankBegin':r['rankBegin'],'rankEnd':r['rankEnd'],'limit':r['limit'],'dropListDesc':desc(r['rewards'])} for r in options['ranking']]
  if name=='privateSelect'and options:
   target['selectDropListDescs']=[desc(r)for r in options['choices']];selected=p['privateActivities'].get('selected',0)
   target['rewards'][0]['dropListDesc']=target['selectDropListDescs'][selected]
  if name=='dream'and options:
   from .activities import EVENT_TILES
   tiles=options['tiles']
   previous=[desc(row) for row in tiles]
   use_default=previous in (['101x5000','20001x5','93x10','23001x5'],['333x1','50670x10','50680x10','50320x10'])
   from .dream_rotation import default_tile
   board_version=options.get('boardMapVersion',0)
   target['fillReward']=desc(options['lap']);target['rewardMap']={str(i):'event'if i in EVENT_TILES else default_tile(i) if use_default or board_version<4 else desc(tiles[(i-1)%4])for i in range(1,59)}
   if board_version==4:target['rewardMap'].update({key:'event'if value=='event'else desc(value)for key,value in options.get('board',{}).items()})
 apply_custom(store,p,now)

def apply_custom(store,p,now=None):
 now=time.time() if now is None else now;maps=p['activity']['map']
 # Old custom DTOs are removed with a tombstone by state.delta when disabled/deleted.
 for key in p.get('privateManagedEventIds',[]):maps.pop(key,None)
 ids=[]
 for item in custom_events(store):
  if item.get('deleted'):continue
  key=item['id'];ids.append(key);w=window(item,now);claimed=store.db.execute('SELECT 1 FROM event_claims WHERE event=? AND player=?',(key,p['id'])).fetchone()if w['period']=='once'else store.db.execute('SELECT 1 FROM event_window_claims WHERE event=? AND player=? AND period=?',(key,p['id'],w['period'])).fetchone()
  loot=item.get('rewards')or([{'entityId':102,'count':item['gem'],'extra':{}}]if item.get('gem')else[])
  level=item.get('minLevel',1);goal=requirement(item.get('requirement'));progress=event_progress(store,p,item,now);eligible=p['level']>=level and progress>=goal['target']
  text=item.get('name',key)if goal['metric']=='none'else EVENT_METRICS[goal['metric']]+': '+str(progress)+' / '+str(goal['target'])
  title=display_text(item.get('name'),key);intro=display_text(item.get('description'),title)
  maps[key]={'name':key,'title':title,'type':'login','desc':intro,'resId':126,'priority':item.get('priority',200),'start_time':w['start']*1000 if item.get('enabled',True)else 0,'end_time':w['end']*1000 if item.get('enabled',True)else 1,'reachMap':{'playerLevel':p['level']},'rewards':[{'dropListDesc':desc(loot),'needMap':{'playerLevel':level},'status':3 if claimed else 2 if w['active']and eligible else 1,'desc':text,'desci18n':text}]}
  if item.get('presentation')=='topup':maps[key].update(resId=109,leftResId=2,itemResId=3)
  claimed_tiers={r[0] for r in store.db.execute('SELECT idx FROM event_tier_claims WHERE event=? AND player=? AND period=?',(key,p['id'],w['period']))}
  for index,tier in enumerate(item.get('extraTiers',[]),1):
   target=tier['target'];label=item.get('name',key) if goal['metric']=='none' else EVENT_METRICS[goal['metric']]+': '+str(progress)+' / '+str(target)
   maps[key]['rewards'].append({'dropListDesc':desc(tier['rewards']),'needMap':{'playerLevel':level},'status':3 if index in claimed_tiers else 2 if w['active'] and p['level']>=level and progress>=target else 1,'desc':label,'desci18n':label})
 p['privateManagedEventIds']=ids


def event_save(body,existing=None):
 name=str(body.get('id','')).strip()
 reserved={'__proto__','constructor','prototype','firstTopUp','againTopUp','againTopUp2','buyCard7day','login8day','triggerTopUp','online_reward','signIn','exchange','dial','payRank','payRankAllServer','costGemRankAllServer','powerRank','pointRankAllServer','dialSvipRankAllServer','task_active2','task_active_advanced','task_active_advanced2','returnGift2','loginReward','login_2','acePack1','acePack2','daily_ticket'}
 if not re.fullmatch(r'[\w -]{1,64}',name)or name in TEMPLATES or name in reserved or name=='dreamActivityPrivateGuard':raise ValueError('ID sự kiện cần 1–64 chữ/số/gạch, không trùng event hệ thống')
 title=str(body.get('name','')).strip()
 if not title or len(title)>100:raise ValueError('Tên sự kiện cần 1–100 ký tự')
 show_icon=body.get('showIcon',(existing or {}).get('showIcon',True))
 if type(show_icon)is not bool:raise ValueError('Trạng thái icon không hợp lệ')
 show_lobby=body.get('showLobby',(existing or {}).get('showLobby',False))
 if type(show_lobby)is not bool:raise ValueError('Trạng thái nút sảnh không hợp lệ')
 out={'id':name,'name':title,**schedule(body),'enabled':body.get('enabled',True),'showIcon':show_icon,'iconOrder':integer(body.get('iconOrder',(existing or {}).get('iconOrder',100)),'Thứ tự icon',0,9999),'iconImage':body.get('iconImage',(existing or {}).get('iconImage','')),'description':str(body.get('description',''))[:1000],'minLevel':integer(body.get('minLevel',1),'Cấp tối thiểu',1,200),'priority':integer(body.get('priority',200),'Thứ tự',1,10000)}
 out['showLobby']=show_lobby
 presentation=body.get('presentation',(existing or {}).get('presentation',''))
 if presentation not in ('','topup'):raise ValueError('Giao diện sự kiện không hợp lệ')
 if presentation:out['presentation']=presentation
 out['requirement']=requirement(body.get('requirement',(existing or {}).get('requirement')))
 if type(out['enabled'])is not bool:raise ValueError('Trạng thái không hợp lệ')
 if 'rewards'in body:out.update(rewards=rewards(body['rewards']),gem=0)
 else:out['gem']=integer(int(body.get('gem',0)),'Gem thưởng',0)
 if not out.get('rewards')and not out['gem']:raise ValueError('Cần ít nhất một phần thưởng')
 tiers=body.get('extraTiers',(existing or {}).get('extraTiers',[]))
 if not isinstance(tiers,list) or len(tiers)>29:raise ValueError('Tối đa 30 mốc thưởng')
 out['extraTiers']=[]
 for tier in tiers:
  if not isinstance(tier,dict):raise ValueError('Mốc thưởng không hợp lệ')
  target=integer(tier.get('target',0),'Mốc nhận quà',0 if out['requirement']['metric']=='none' else 1,MAX_EVENT_TARGET)
  if out['requirement']['metric']=='none' and target!=0:raise ValueError('Quà theo lịch không có điều kiện tiến độ')
  out['extraTiers'].append({'target':target,'rewards':rewards(tier.get('rewards',[]))})
 if existing and existing.get('deleted'):raise ValueError('ID đã lưu trữ, hãy tạo ID mới để giữ lịch sử nhận thưởng')
 return out


def claim_custom(store,p,name,index):
 row=store.db.execute('SELECT data FROM events WHERE id=?',(name,)).fetchone()
 if not row:raise ValueError('Event không tồn tại')
 item=json.loads(row[0]);w=window(item)
 if not w['active']or p['level']<item.get('minLevel',1):raise ValueError('Sự kiện đóng hoặc chưa đủ cấp')
 goal=requirement(item.get('requirement'))
 tiers=item.get('extraTiers',[])
 if index<0 or index>len(tiers):raise ValueError('Mốc thưởng không tồn tại')
 target=goal['target'] if index==0 else tiers[index-1]['target']
 if event_progress(store,p,item)<target:raise ValueError('Chưa đạt mốc sự kiện')
 if index:
  store.db.execute('INSERT INTO event_tier_claims VALUES(?,?,?,?)',(name,p['id'],w['period'],index))
 elif w['period']=='once':store.db.execute('INSERT INTO event_claims VALUES(?,?)',(name,p['id']))
 else:store.db.execute('INSERT INTO event_window_claims VALUES(?,?,?)',(name,p['id'],w['period']))
 from .adventure import grant
 loot=tiers[index-1]['rewards'] if index else item.get('rewards')or([{'entityId':102,'count':item['gem'],'extra':{}}]if item.get('gem')else[])
 return grant(p,loot)


def calendar(store,start,end):
 integer(start,'Từ ngày',0,4102444800);integer(end,'Đến ngày',0,4102444800)
 if not 0<end-start<=366*86400:raise ValueError('Xem lịch tối đa 366 ngày')
 events=[]
 from .sp_events import config
 rows=[{**b,'name':b['name'],'source':'sp','repeat':'none'}for b in config(store)['banners']]+custom_events(store)+[{**cfg,'id':name,'name':title,'source':'builtin'}for name,(title,_)in TEMPLATES.items()if'start'in(cfg:=configured(store,name))]
 for e in rows:
  if e.get('deleted'):continue
  step={'daily':86400,'weekly':604800}.get(e.get('repeat'),0);i=max(0,(start-e['end'])//step)if step else 0
  while True:
   a=e['start']+i*step;b=e['end']+i*step;until=e.get('until',0)
   if a>=end or until and a>=until:break
   if b>start:events.append({'id':e['id'],'name':e.get('name',e['id']),'start':a,'end':min(b,until)if until else b,'enabled':e.get('enabled',True),'source':e.get('source','custom'),'repeat':e.get('repeat','none')})
   if not step:break
   i+=1
   if len(events)>2000:raise ValueError('Lịch quá dày, hãy thu hẹp khoảng ngày')
 return events
