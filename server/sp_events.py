"""Authored SP campaign rules over existing ENG client panels; no original launch calendar."""
import copy,datetime,hashlib,secrets,time
from .state import integer,consume
from .inventory import entities,entity
from . import liveops
KEY='sp-banners'
PREFIX='spEvent_'
# Exclusive title descriptions in the original entity table identify each hero.
SP_TITLES={55:601,56:602,57:603,58:604,60:605,61:606,62:607,76:608,77:609,78:610,79:611,80:612,81:613,82:615,83:614,84:616,85:617,86:618,87:619,88:620}

def role_catalog():
 es=entities();tickets={r.get('extra',{}).get('wishSpClassId'):r['kindId']for r in es.values()if r.get('extra',{}).get('wishSpClassId')};seen={}
 for r in es.values():
  cid=r.get('classId')
  if r['type']=='role'and cid in tickets and (cid not in seen or r['kindId']%100==4):seen[cid]={'roleId':r['kindId'],'classId':cid,'ticketId':tickets[cid],'titleId':SP_TITLES.get(cid),'soulId':next((x['kindId'] for x in es.values() if x['type']=='soul' and x.get('classId')==cid),None)}
 return sorted(seen.values(),key=lambda r:r['classId'])

def reference_pool(role):
 """27 rewards and rates visible in the X7 Vegito Blue screenshots; weights sum to 10000."""
 selected=next(x for x in role_catalog() if x['roleId']==role)
 rows=[(role,1,30),(102,100000,10),(730,1,50),(315,1,30),(314,1,60),(selected['titleId'],1,10),(selected['soulId'],10,200),(341,7,1000),(712,1,100),(707,1,140),(108,200000,800),(729,1,130),(22001,5,900),(21003,3,800),(313,1,140),(312,1,450),(311,1,600),(20004,4,800),(113,2,800),(114,2,370),(117,2,100),(23001,30,1000),(23002,30,630),(322,1,400),(323,1,300),(324,1,100),(325,1,50)]
 return [{'entityId':kind,'count':count,'extra':{'star':3} if kind==role else {},'weight':weight} for kind,count,weight in rows]

def defaults(role=105504):
 r=entity(role);ticket=next((x['ticketId']for x in role_catalog()if x['classId']==r.get('classId')),None)
 if ticket is None:raise ValueError('Tướng không có vé/ảnh SP tương thích trong client ENG')
 loot=lambda kind,n:[{'entityId':kind,'count':n,'extra':{}}]
 selected=next(x for x in role_catalog() if x['classId']==r.get('classId'));soul=selected['soulId'];title=selected['titleId']
 # Screenshot reference: 313 is the level-3 stone box; 702 is the blue companion box.
 login=[
  {'target':1,'base':loot(ticket,2),'advanced':loot(ticket,5)+loot(342,10)},
  {'target':2,'base':loot(ticket,2),'advanced':loot(ticket,5)+loot(313,1)},
  {'target':3,'base':loot(ticket,2),'advanced':loot(ticket,5)+loot(108,800000)},
  {'target':4,'base':loot(soul,20),'advanced':loot(soul,30)+loot(342,10)},
  {'target':5,'base':loot(soul,40),'advanced':loot(soul,30)+loot(342,10)},
 ]
 hero=[{'entityId':role,'count':1,'extra':{'star':3}}]
 tiers=[
  (0,loot(ticket,1),loot(ticket,2)+loot(102,1500)),
  (100,loot(120,1),loot(313,2)+loot(soul,20)),
  (100,loot(342,1),loot(21003,5)+loot(20004,10)),
  (200,loot(ticket,1),loot(ticket,2)+loot(102,2000)),
  (200,loot(23002,30),hero+loot(102,3000)),
  (300,loot(102,1000),loot(120,4)+loot(113,3)),
  (300,loot(ticket,2),loot(ticket,3)+loot(102,4000)),
  (400,loot(342,2),loot(120,4)+loot(117,3)),
  (400,loot(120,2),loot(702,1)+loot(108,500000)),
  (500,loot(23002,30),loot(ticket,3)+loot(102,5000)),
 ]
 topup=[{'target':n*100,'rewards':loot(ticket,count)} for n,count in [(300,2),(500,3),(1000,5),(2000,5),(5000,7),(10000,10),(20000,15),(50000,20),(100000,30),(150000,40),(200000,50)]]
 return {'roleId':role,'ticketId':ticket,'costGem':2000,'dailyGemLimit':60,'maxLuck':100,'pool':reference_pool(role),'login':login,'pass':[{'target':target,'base':base,'advanced':advanced} for target,base,advanced in tiers],'topup':topup,'rankingMetric':'wish_draws','ranking':[{'rankBegin':1,'rankEnd':1,'rewards':loot(ticket,20)},{'rankBegin':2,'rankEnd':10,'rewards':loot(ticket,5)}],'offers':[{'costGem':price,'currency':'voucher','limit':limit,'rewards':loot(ticket,n)+loot(102,gem)+loot(98,gem)}for price,limit,n,gem in [(128,1,2,1280),(328,1,6,3280),(648,3,12,6480),(1000,6,20,10000),(2000,999,40,20000)]],'heroReward':loot(title,1) if title else [],'loginUnlockGem':300,'passUnlockGem':600,'loginUnlockCurrency':'voucher','passUnlockCurrency':'voucher'}

def config(store):return liveops.record(store,KEY,{'banners':[]})

def validate(body):
 ident=str(body.get('id',''))
 import re
 if ident in ('__proto__','constructor','prototype')or not re.fullmatch('[A-Za-z0-9_-]{1,40}',ident):raise ValueError('ID banner cần 1–40 chữ/số/_/-')
 d=defaults(integer(body.get('roleId'),'Tướng SP',1));out={'id':ident,'name':str(body.get('name','')).strip()[:80]or'Sự kiện SP','enabled':body.get('enabled',True),**liveops.schedule({'start':body.get('start'),'end':body.get('end')})}
 if type(out['enabled'])is not bool:raise ValueError('Trạng thái không hợp lệ')
 for key,lo,hi in [('costGem',1,100000),('dailyGemLimit',1,1000),('maxLuck',2,1000),('loginUnlockGem',0,1000000),('passUnlockGem',0,1000000)]:out[key]=integer(body.get(key,d[key]),key,lo,hi)
 for key in ('loginUnlockCurrency','passUnlockCurrency'):
  value=body.get(key,'gem')
  if value not in ('gem','voucher'):raise ValueError('Chọn Gem hoặc vé nạp để mở khóa')
  out[key]=value
 metric=body.get('rankingMetric','wish_draws')
 if metric not in ('wish_draws','voucher_spent'):raise ValueError('Chọn lượt Ước Nguyện hoặc vé nạp đã tiêu cho BXH')
 out['rankingMetric']=metric
 out.update(roleId=d['roleId'],ticketId=d['ticketId'])
 pool=body.get('pool',d['pool'])
 if not isinstance(pool,list)or not 1<=len(pool)<=30:raise ValueError('Bảng quay cần 1–30 phần thưởng')
 out['pool']=[]
 for i,row in enumerate(pool):
  rr=liveops.rewards([row])[0]
  if (i==0 and rr['entityId']!=d['roleId'])or(i>0 and entity(rr['entityId'])['type']=='role'):raise ValueError('Ô đầu phải là tướng banner; các ô còn lại là vật phẩm')
  out['pool'].append({**rr,'weight':integer(row.get('weight'),'Trọng số',1,10**9)})
 for key in ('login','pass','topup'):
  rows=body.get(key,d[key])
  if not isinstance(rows,list)or not 1<=len(rows)<=30:raise ValueError('Cần 1–30 mốc '+key)
  out[key]=[];last=-1
  for row in rows:
   target=integer(row.get('target'),'Mốc',0 if key=='pass' else 1,10**9)
   if target<last or (target==last and key!='pass'):raise ValueError('Mốc phải tăng dần; chỉ chiến lệnh được có nhiều ô cùng cấp')
   last=target;v={'target':target}
   for field in (('rewards',)if key=='topup'else('base','advanced')):
    v[field]=liveops.rewards(row.get(field,[]))
    if key in ('login','pass')and len(v[field])>(1 if field=='base'else 2 if key=='login'else 3):raise ValueError('Quá số ô thưởng của client ENG')
    if key=='login'and any(entity(x['entityId'])['type']=='role'for x in v[field]):raise ValueError('Màn đăng nhập SP chỉ hỗ trợ vật phẩm/mảnh, không tướng nguyên')
   out[key].append(v)
 out['ranking']=[];last=0
 rows=body.get('ranking',d['ranking'])
 if not isinstance(rows,list)or not 1<=len(rows)<=20:raise ValueError('Cần 1–20 mốc BXH')
 for row in rows:
  a=integer(row.get('rankBegin'),'Hạng đầu',1,10000);z=integer(row.get('rankEnd'),'Hạng cuối',a,10000)
  if a<=last:raise ValueError('Các khoảng hạng không được chồng nhau')
  last=z;out['ranking'].append({'rankBegin':a,'rankEnd':z,'limit':integer(row.get('limit',0),'Điểm tối thiểu',0,10**9),'rewards':liveops.rewards(row.get('rewards',[]))})
 rows=body.get('offers',d['offers'])
 if not isinstance(rows,list)or len(rows)>10:raise ValueError('Tối đa 10 gói vé')
 out['offers']=[]
 for r in rows:
  currency=r.get('currency','gem')
  if currency not in ('gem','voucher'):raise ValueError('Chọn Gem hoặc vé nạp')
  out['offers'].append({'costGem':integer(r.get('costGem'),'Giá gói',1,10**9),'currency':currency,'limit':integer(r.get('limit'),'Giới hạn mỗi ngày',1,999),'rewards':liveops.rewards(r.get('rewards',[]))})
 out['heroReward']=liveops.rewards(body.get('heroReward',d['heroReward']),allow_empty=True)
 if out['heroReward'] and not any(entity(r['entityId'])['type']=='title' for r in out['heroReward']):raise ValueError('Quà danh hiệu cần ít nhất một vật phẩm danh hiệu')
 if body.get('exchange') is not None:
  x=body['exchange']
  if not isinstance(x,dict) or type(x.get('enabled')) is not bool:raise ValueError('Quầy đổi banner không hợp lệ')
  money=integer(x.get('moneyId'),'Vật phẩm đổi',1);currency=entity(money)
  if currency['type']=='role':raise ValueError('Không dùng tướng làm tiền đổi')
  entries=x.get('rows',[])
  if not isinstance(entries,list) or len(entries)>50 or x['enabled'] and not entries:raise ValueError('Quầy đổi cần 1–50 dòng')
  rows=[];seen=set()
  for entry in entries:
   ident=integer(entry.get('id'),'Mã dòng',1,100000)
   if ident in seen:raise ValueError('Mã dòng đổi bị trùng')
   seen.add(ident);loot=liveops.rewards(entry.get('rewards',[]))
   if len(loot)!=1 or entity(loot[0]['entityId'])['type']=='role':raise ValueError('Mỗi dòng đổi cần một vật phẩm hoặc mảnh')
   rows.append({'id':ident,'entityId':loot[0]['entityId'],'count':loot[0]['count'],'extra':loot[0]['extra'],'price':integer(entry.get('price'),'Giá',1,10**9),'maxBuyTimes':integer(entry.get('maxBuyTimes'),'Giới hạn',1,10000)})
  out['exchange']={'enabled':x['enabled'],'moneyId':money,'list':rows}
 return out

def save(store,body):
 cfg=config(store);b=validate(body);
 if liveops.record(store,'sp-settled:'+b['id']):raise ValueError('Đợt đã kết toán; hãy tạo ID mới')
 old=next((r for r in cfg['banners']if r['id']==b['id']),None)
 if old and 'heroReward' not in body:b['heroReward']=old.get('heroReward',[])
 if old and old.get('exchange') and 'exchange' not in b:b['exchange']=old['exchange']
 if old and old.get('exchange') and b.get('exchange'):
  previous=old['exchange']['list'];new=b['exchange']['list']
  if [r['id'] for r in new[:len(previous)]]!=[r['id'] for r in previous]:raise ValueError('Giữ mã và thứ tự dòng cũ để bảo toàn lượt đổi')
 if old and len(b['offers'])<len(old['offers']):raise ValueError('Giữ số gói đã tạo để bảo toàn lịch sử mua; tăng giá/giảm giới hạn để đóng gói')
 rows=[r for r in cfg['banners']if r['id']!=b['id']]+[b]
 store_banners(store,rows,body.get('version'))

def store_banners(store,rows,version=None):
 if len({goods_ids(r)for r in rows})!=len(rows):raise ValueError('Mã gói bị trùng; hãy dùng ID banner khác')
 if len(rows)>100:raise ValueError('Tối đa 100 banner')
 rows.sort(key=lambda r:(r['start'],r['id']))
 active=[r for r in rows if r['enabled']]
 if any(a['end']>b['start']for a,b in zip(active,active[1:])):raise ValueError('Lịch SP bị chồng nhau; mỗi thời điểm chỉ một tướng')
 liveops.put(store,KEY,{'banners':rows},version)

def create_schedule(store,body):
 """Use ENG's verified roster, never imply its ID order is a release calendar."""
 if body.get('source')!='eng-client':raise ValueError('Chưa có lịch X7 được xác minh; chỉ dùng danh sách ENG')
 roles=body.get('roleIds')
 if not isinstance(roles,list)or not 1<=len(roles)<=20:raise ValueError('Chọn 1–20 tướng SP')
 allowed={r['roleId']for r in role_catalog()}
 roles=[integer(r,'Tướng SP',1)for r in roles]
 if len(set(roles))!=len(roles)or any(r not in allowed for r in roles):raise ValueError('Tướng không thuộc danh sách ENG hoặc bị trùng')
 days=integer(body.get('days'),'Số ngày mỗi banner',1,30)
 start=integer(body.get('start'),'Bắt đầu',1,4102444800)
 if start+len(roles)*days*86400>4102444800:raise ValueError('Lịch quá dài')
 token=secrets.token_hex(6);rows=copy.deepcopy(config(store)['banners'])
 from .admin import item_view
 for i,role in enumerate(roles):
  banner=validate({**defaults(role),'id':'ENG_'+token+'_'+str(i+1),'name':'SP · '+item_view(entity(role))['name'].strip(),'start':start+i*days*86400,'end':start+(i+1)*days*86400,'enabled':True})
  rows.append(banner)
 store_banners(store,rows,body.get('version'))

def apply_reference_to_saved(store,body):
 cfg=config(store);rows=copy.deepcopy(cfg['banners']);now=time.time();changed=0
 for b in rows:
  if b['end']<=now or liveops.record(store,'sp-settled:'+b['id']):continue
  d=defaults(b['roleId']);b['pool']=d['pool'];b['heroReward']=d['heroReward'];changed+=1
 if not changed:raise ValueError('Không có banner hiện tại hoặc sắp chạy để cập nhật')
 store_banners(store,rows,body.get('version'))

def apply_reference_prices(store,body):
 cfg=config(store);rows=copy.deepcopy(cfg['banners']);banner=next((b for b in rows if b['id']==str(body.get('id',''))),None)
 if not banner:raise ValueError('Không tìm thấy banner')
 reference=defaults(banner['roleId'])['offers']
 if len(banner['offers'])!=len(reference):raise ValueError('Số gói banner không khớp mẫu X7; hãy chỉnh tay từng gói')
 for row,ref in zip(banner['offers'],reference):row['currency']=ref['currency'];row['costGem']=ref['costGem']
 store_banners(store,rows,body.get('version'))

def apply_full_reference_to_saved(store,body):
 # Never reinterpret a player's existing reward-claim indices.
 import json
 cfg=config(store);rows=copy.deepcopy(cfg['banners']);now=time.time()
 targets=[b for b in rows if b['end']>now and not liveops.record(store,'sp-settled:'+b['id'])]
 if not targets:raise ValueError('Không có banner hiện tại hoặc sắp chạy để cập nhật')
 for record in store.db.execute('SELECT data FROM players'):
  player=json.loads(record[0]);states=player.get('privateActivities',{}).get('spCampaigns',{})
  for b in targets:
   claims=states.get(b['id'],{}).get('claims',{})
   if any(claims.get(PREFIX+b['id']+'_'+suffix) for suffix in ('login','loginAdvanced','pass','passAdvanced','topup')):
    raise ValueError('Banner '+b['name']+' đã có người nhận quà; hãy tạo kỳ mới để giữ lịch sử thưởng')
 for b in targets:
  draft=defaults(b['roleId']);old=b.get('offers',[])
  for i,row in enumerate(draft['offers']):
   if i<len(old):
    row['costGem']=old[i]['costGem'];row['currency']=old[i].get('currency','gem')
  draft['offers']+=copy.deepcopy(old[len(draft['offers']):])
  for key in ('pool','heroReward','login','pass','topup','offers'):b[key]=draft[key]
 store_banners(store,rows,body.get('version'))

def current(store,now=None):
 now=time.time()if now is None else now
 if not liveops.is_open(store,'privateSpWish',now):return None
 return next((b for b in config(store)['banners']if b['enabled']and b['start']<=now<b['end']),None)

def rotation_banner(store,now=None):
 """Hero used by SP shard boxes: current banner, then next scheduled banner."""
 now=time.time()if now is None else now
 banners=[b for b in config(store)['banners']if b.get('enabled') and b.get('roleId')]
 active=[b for b in banners if b['start']<=now<b['end']]
 if active:return max(active,key=lambda b:(b['start'],b['id']))
 upcoming=[b for b in banners if b['start']>now]
 if upcoming:return min(upcoming,key=lambda b:(b['start'],b['id']))
 ended=[b for b in banners if b['end']<=now]
 return max(ended,key=lambda b:(b['end'],b['start'],b['id']))if ended else None

def state(p,b):return p['privateActivities'].setdefault('spCampaigns',{}).setdefault(b['id'],{'days':[],'luck':0,'times':0,'gemDay':'','gemTimes':0,'claims':{},'offers':{},'credit':0})

def goods_ids(b):return 1000000+(int.from_bytes(hashlib.sha256(b['id'].encode()).digest()[:4],'big')%9000000)*100

def offers(store,p,b):
 s=state(p,b);out={};base=goods_ids(b)
 for i,row in enumerate(b['offers']+[{'costGem':b['loginUnlockGem'],'currency':b.get('loginUnlockCurrency','gem'),'limit':1,'rewards':[]},{'costGem':b['passUnlockGem'],'currency':b.get('passUnlockCurrency','gem'),'limit':1,'rewards':[]}]):
  ident=base+i;unlock='login'if i==len(b['offers'])else'pass'if i==len(b['offers'])+1 else None
  used=int(s.get(unlock+'Unlocked',False))if unlock else s['offers'].get(s['gemDay']+':'+str(i),0)
  voucher=row.get('currency','gem')=='voucher';price=row['costGem']
  out[str(ident)]={'id':ident,'name':('Mở khóa '+unlock)if unlock else b['name']+(' · Mua tướng 'if any(entity(r['entityId'])['type']=='role'for r in row['rewards'])else' · Gói vé ')+str(i+1),'price':price,'privateCostGem':0 if voucher else price,'show':str(price)+(' vé' if voucher else ' Gem'),'gem':0,'gift':0,'dailyGem':0,'priceRate':1,'isNoUsePoint':not voucher,'spBannerId':b['id'],'spOfferIndex':i,'privateLimit':row['limit'],'privateUsed':used,'needPoint':price if voucher else 0,'point':False,'desc':'Đổi bằng vé nạp' if voucher else 'Đổi bằng Gem trong game.'}
 return out

def refresh(store,p):
 maps=p['activity']['map']
 for name in ('scorePoint2','scorePoint3'):
  item=p['activity'].get('scorePointInfoMap',{}).get(name,{}).get('activityItem')
  if item:item.pop('spClassId',None)
 # The native SP panel lists every open activity with spClassId. Clear stale
 # recruit banners there so only the scheduled SP wish banner is shown.
 for k in list(maps):
  if k.startswith(PREFIX):maps.pop(k)
 p['activity'].pop('spWishRankAllServer',None)
 # Drop stale generated goods on banner rollover.
 goods=p['extra']['goodsList']
 for k in list(goods):
  if goods[k].get('spBannerId'):goods.pop(k)
 cfg=config(store)
 if not cfg['banners']:return
 b=current(store)
 if not b:
  maps['privateSpWish'].update(start_time=0,end_time=1);p['rankScores']['sp_wish_times']=0;return
 from .activities import event,reward
 s=state(p,b);now=time.time();day=datetime.datetime.fromtimestamp(now,liveops.ZONE).date().isoformat()
 if day not in s['days']:s['days'].append(day)
 if s['gemDay']!=day:s.update(gemDay=day,gemTimes=0)
 cid=entity(b['roleId'])['classId'];a=b['start']*1000;z=b['end']*1000
 maps['privateSpWish']=event('privateSpWish','spWish',a,z,{'wishTimes':s['luck'],'spWishGemTimes':s['gemTimes']},[],spClassId=cid,maxLuck=b['maxLuck'],costGem=b['costGem'],costGemMaxTiems=b['dailyGemLimit'],rdDropListDesc=','.join(liveops.desc([r])+'_W'+str(r['weight'])for r in b['pool']))
 maps['privateSpWish']['priority']=100
 if b.get('rankingMetric','wish_draws')=='voucher_spent':
  rank_score=store.db.execute('SELECT coalesce(sum(amount),0)FROM event_metrics WHERE player=?AND metric=?AND created>=?AND created<?',(p['id'],'voucher_spent',b['start'],b['end'])).fetchone()[0]
 else:rank_score=s['times']
 p['rankScores']['sp_wish_times']=rank_score
 p['activity']['spWishRankAllServer']=event('spWishRankAllServer_'+b['id'],'rank',a,z,{},[dict(reward(liveops.desc(r['rewards']),{},False,{}),status=1,rankBegin=r['rankBegin'],rankEnd=r['rankEnd'],limit=r.get('limit',0))for r in b.get('ranking',[])],spClassId=cid,regionMap={},limitDesc='')
 p['activity']['spWishRankAllServer'].update(desc='BXH '+('Tích vé' if b.get('rankingMetric')=='voucher_spent' else 'Ước Nguyện')+' · thưởng qua thư',priority=200)
 goods.update(offers(store,p,b));base=goods_ids(b)
 def made(suffix,typ,title,reach,rows,priority):
  name=PREFIX+b['id']+'_'+suffix;claimed=s['claims'].get(name,[])
  v=event(name,typ,a,z,reach,[reward(liveops.desc(loot),need,i in claimed,reach)for i,(need,loot)in enumerate(rows)],spClassId=cid)
  v.update(desc=title,priority=priority,privateSpBanner=b['id']);maps[name]=v;return v
 for typ,key,need,progress,title,priority in [('login','login','loginDays',len(s['days']),'Phúc lợi đăng nhập',400),('taskActive','pass','taskActivePoint',store.db.execute('SELECT coalesce(sum(amount),0)*20 FROM event_metrics WHERE player=? AND metric=? AND created>=? AND created<?',(p['id'],'adventure_wins',b['start'],b['end'])).fetchone()[0]+s.get('passFilled',0),'SK Chiến lệnh',500)]:
  rows=b[key];unlockKey='buyGoods_'+str(base+len(b['offers'])+(key=='pass'));unlocked=int(s.get(key+'Unlocked',False)or b[key+'UnlockGem']==0)
  made(key,typ,title,{need:progress},[({need:r['target']},r['base'])for r in rows],priority)
  made(key+'Advanced',typ+'Advanced',title+' · Tinh anh',{need:progress,unlockKey:unlocked},[({need:r['target'],unlockKey:1},r['advanced'])for r in rows],priority+1)
 made('topup','topUpMoney','Phúc lợi tiêu vé nạp',{'topUpMoney':s['credit']},[({'topUpMoney':r['target']},r['rewards'])for r in b['topup']],600)
 if b.get('heroReward'):
  owns=int(any(entity(role.get('kindId'))['classId']==cid for role in p['team']['roles'].values()))
  made('heroReward','heroReward','Sở hữu tướng · quà danh hiệu',{'ownsBannerHero':owns},[({'ownsBannerHero':1},b['heroReward'])],550)
 rows=[];reach={}
 for i,r in enumerate(b['offers']):
  key='buyGoods_'+str(base+i);reach[key]=s['offers'].get(day+':'+str(i),0);rows.append(({key:reach[key]+1},r['rewards']))
 if rows:
  dto=made('offers','buyGoods','Quà giá trị · vé nạp / Gem',reach,rows,300)
  for i,r in enumerate(dto['rewards']):
   bought=reach['buyGoods_'+str(base+i)];limit=b['offers'][i]['limit']
   r.update(desc='Đã mua '+str(bought)+'/'+str(limit)+' · Còn '+str(max(0,limit-bought)),buyMaxTimes=limit,buyTimes=bought,status=1 if bought<limit else 3)


def purchase(store,p,action,args):
 b=current(store)
 if not b:raise ValueError('Banner SP đã kết thúc')
 ident=integer(args.get('id')if action=='buyGemGoods'else args.get('goodsId'),'Gói SP',1);catalog=offers(store,p,b);offer=catalog.get(str(ident))
 if not offer:raise ValueError('Gói SP không còn trong banner')
 s=state(p,b);i=offer['spOfferIndex'];n=len(b['offers'])
 if offer['privateUsed']>=offer['privateLimit']:raise ValueError('Đã hết lượt mua')
 voucher=(b['offers'][i].get('currency','gem')=='voucher') if i<n else (b.get(('login' if i==n else 'pass')+'UnlockCurrency','gem')=='voucher')
 if voucher:
  if action!='costTopUpPoint':raise ValueError('Gói này chỉ mua bằng vé thường')
  from .state import stack_count
  kinds=(2,);remaining=offer['price']
  if sum(stack_count(p,k) for k in kinds)<remaining:raise ValueError('Không đủ vé nạp')
  for kind in kinds:
   take=min(remaining,stack_count(p,kind))
   if take:consume(p,kind,take);remaining-=take
  s['credit']+=offer['price']
 else:
  if action!='buyGemGoods' or integer(args.get('costGem'),'Giá Gem',0)!=offer['price']:raise ValueError('Giá hoặc loại tiền đã đổi')
  if offer['price']:consume(p,102,offer['price'])
 if i>=n:s[('login'if i==n else'pass')+'Unlocked']=True;return {}
 from .adventure import grant
 s['offers'][s['gemDay']+':'+str(i)]=offer['privateUsed']+1
 return grant(p,b['offers'][i]['rewards'])

def claim(store,p,name,index):
 b=current(store);dto=p['activity']['map'].get(name)
 if not b or not dto or dto.get('privateSpBanner')!=b['id']or name.endswith('_offers'):raise ValueError('Phần thưởng SP không còn mở')
 if not 0<=index<len(dto['rewards'])or dto['rewards'][index]['status']!=2:raise ValueError('Chưa đạt mốc hoặc đã nhận')
 s=state(p,b);s['claims'].setdefault(name,[]).append(index)
 from .adventure import grant
 from .item_actions import description
 return grant(p,description(dto['rewards'][index]['dropListDesc']))


def settle(store):
 """End-of-banner mail exactly once, including players offline at rollover."""
 import json,secrets
 for b in config(store)['banners']:
  key='sp-settled:'+b['id']
  if not b['enabled']or time.time()<b['end']or liveops.record(store,key):continue
  with store.transaction():
   if liveops.record(store,key):continue
   voucher_scores={}
   if b.get('rankingMetric')=='voucher_spent':
    voucher_scores={r['player']:r['score']for r in store.db.execute('SELECT player,coalesce(sum(amount),0)AS score FROM event_metrics WHERE metric=?AND created>=?AND created<? GROUP BY player',('voucher_spent',b['start'],b['end']))}
   people=[]
   for row in store.db.execute('SELECT data FROM players'):
    p=json.loads(row[0]);s=p.get('privateActivities',{}).get('spCampaigns',{}).get(b['id'],{});score=voucher_scores.get(p['id'],0)if b.get('rankingMetric')=='voucher_spent'else s.get('times',0)
    if score>0 and not p.get('isBan'):people.append((p,score))
   people.sort(key=lambda v:(-v[1],v[0]['id']));awards=[]
   for rank,(p,score)in enumerate(people,1):
    rule=next((r for r in b.get('ranking',[])if r['rankBegin']<=rank<=r['rankEnd']),None)
    loot=rule['rewards']if rule and score>=rule.get('limit',0)else None
    if not loot:continue
    if len(p['extra']['mails'])>=200:return # Retry safely after the player clears mail.
    awards.append((p,score,rank,loot))
   for p,score,rank,loot in awards:
    measure='vé đã tiêu'if b.get('rankingMetric')=='voucher_spent'else'lượt Ước Nguyện'
    mail={'_id':secrets.token_hex(12),'senderId':0,'senderName':'Hệ thống','title':b['name']+' · BXH #'+str(rank),'body':'Kết toán '+measure+': '+str(score)+'. Luật thưởng riêng của server.','status':1,'isSys':True,'dropList':copy.deepcopy(loot),'ctime':int(time.time()*1000)}
    p['extra']['mails'].append(mail);store.save(p);store.notify(p['userId'],'onNewMail',{'mail':mail})
   liveops.put(store,key,{'participants':len(people),'mails':len(awards),'settled':int(time.time())})
   store.audit('sp_settlement',{'banner':b['id'],'participants':len(people),'mails':len(awards)})
