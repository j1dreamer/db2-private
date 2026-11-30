"""Per-player progress controls; does not grant or revoke items."""
import json
from .state import integer
from . import endless,expedition,adventure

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
 elif op=='daily_stage_attempts':
  typ=integer(body.get('mapType'),'Loại ải',1,6)
  p['smapTimesMap'].pop(str(typ),None);p['vip'].setdefault('resetSmapTimesTimesMap',{}).pop(str(typ),None)
  if typ==5:p['vip']['buyMapType5Times']=0
  store.db.execute('DELETE FROM adventure_runs WHERE player=?',(player,))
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
 store.save(p);store.audit('admin_progress_change',{'player':player,'operation':op,'mapType':body.get('mapType'),'eventId':body.get('eventId'),'before':before,'after':info(p)})
 return p
