"""Server-driven endless runs using the existing authoritative battle handlers."""
import asyncio, copy, json, time
from . import endless, expedition
from .battle import validate_team, build_team, simulate_async
from .state import integer

class AutoAdventure:
 def __init__(self,store,flush=lambda:None,is_online=lambda account:False):
  self.store=store;self.flush=flush;self.is_online=is_online;self.tasks={}
  store.db.execute('CREATE TABLE IF NOT EXISTS auto_adventure (account INTEGER PRIMARY KEY, data TEXT NOT NULL)')
  # A restart is an interruption, never silently spend more resources.
  for row in store.db.execute('SELECT account,data FROM auto_adventure').fetchall():
   data=json.loads(row['data'])
   if data.get('status')=='running':
    self._discard_pending(data)
    data.update(status='interrupted',reason='Server restarted',updated=int(time.time()))
    self._save(row['account'],data)
 def _discard_pending(self,data):
  pending=data.pop('pending',None)
  if not pending:return
  row=self.store.db.execute('SELECT data FROM pvp_runs WHERE player=? AND mode=?',(data['player'],pending['slot'])).fetchone()
  if row and row['data']==pending['data']:
   self.store.db.execute('DELETE FROM pvp_runs WHERE player=? AND mode=?',(data['player'],pending['slot']))
 def _save(self,account,data):
  data['updated']=int(time.time())
  self.store.db.execute('INSERT INTO auto_adventure(account,data) VALUES(?,?) ON CONFLICT(account) DO UPDATE SET data=excluded.data',(account,json.dumps(data,ensure_ascii=False)))
 def _notify(self,account,result):
  # Do not remove an unrelated foreground loading indicator on the client.
  payload=copy.deepcopy(result);payload['_temp']={'route':'autoAdventure'}
  self.store.notify(account,'onSync',payload);self.flush()
 def status(self,account):
  row=self.store.db.execute('SELECT data FROM auto_adventure WHERE account=?',(account,)).fetchone()
  return json.loads(row['data']) if row else {'status':'idle'}
 def arena_team(self,account):
  from . import arena
  p=self.store.player(account)
  if not p:raise ValueError('Không tìm thấy nhân vật')
  with self.store.transaction():arena.ensure(self.store,p)
  p=self.store.player(account);team=validate_team(p,p['arena'].get('defenseTeamIndexs',[]));ships=p['arena'].get('defenseShipIndexs',[])
  build_team(p,team,ships)
  return {'team':team,'ships':ships,'heroes':[{'idx':idx,'kindId':p['team']['roles'][str(idx)]['kindId']} for idx in team]}
 def prepare(self,account,team,ships,max_losses,mode='endless'):
  if account in self.tasks and not self.tasks[account].done():raise ValueError('Đã có chuyến tự đi đang chạy')
  p=self.store.player(account)
  if not p:raise ValueError('Không tìm thấy nhân vật')
  if mode!='endless':raise ValueError('Treo offline chỉ hỗ trợ Xà Đạo')
  max_losses=integer(max_losses,'Ngưỡng thua',1,20)
  indices=validate_team(p,team);ships=ships if ships is not None else []
  build_team(p,indices,ships)
  slot='endless' if mode=='endless' else 'expedition:expedition'
  if self.store.db.execute('SELECT 1 FROM pvp_runs WHERE player=? AND mode=? AND expires>?',(p['id'],slot,time.time())).fetchone():raise ValueError('Đang có trận khác; hoàn tất trận trước')
  floor=endless.top(p,401) if mode=='endless' else p['expedition']['passId']
  if floor>=5000:raise ValueError('Đã đạt tầng 5000')
  return p,indices,ships,max_losses,floor
 def start(self,account,team,ships,max_losses,mode='endless'):
  if self.is_online(account):raise ValueError('Cần thoát game trước khi treo offline')
  p,indices,ships,max_losses,floor=self.prepare(account,team,ships,max_losses,mode)
  data={'status':'running','mode':mode,'player':p['id'],'team':indices,'ships':list(map(str,ships)),'lossLimit':max_losses,'losses':0,'wins':0,'floor':floor,'reason':'','stopRequested':False}
  self._save(account,data);self.tasks[account]=asyncio.create_task(self._run(account))
  return data
 def stop(self,account):
  data=self.status(account)
  if data.get('status')=='running':data['stopRequested']=True;self._save(account,data)
  return data
 async def stop_for_login(self,account):
  task=self.tasks.get(account)
  if task and not task.done():
   task.cancel();await asyncio.gather(task,return_exceptions=True)
   data=self.status(account);data.update(status='stopped',reason='Đã dừng khi đăng nhập',stopRequested=True);self._save(account,data)
 async def _run(self,account):
  data=self.status(account)
  try:
   if data['mode']=='expedition':
    await self._run_expedition(account)
    return
   while not data.get('stopRequested'):
    if self.is_online(account):data.update(status='stopped',reason='Đã dừng khi đăng nhập');break
    p=self.store.player(account);floor=endless.top(p,401)+1
    if floor>5000:data.update(status='complete',reason='Đã đạt tầng 5000',floor=floor-1);break
    smap=next((v for v in endless.maps().values() if v['bmapId']==401 and v['no']==floor),None)
    if not smap:data.update(status='complete',reason='Đã hết tầng');break
    args={'bmapId':401,'smapId':smap['kindId'],'teamIndexs':data['team'],'shipIdxs':data['ships'],'endlessDataRevision':2}
    result=endless.begin(self.store,account,args);seed=result['_temp']['seed']
    row=self.store.db.execute("SELECT data FROM pvp_runs WHERE player=? AND mode='endless'",(p['id'],)).fetchone()
    if not row:raise ValueError('Không tạo được trận Xà Đạo')
    run=json.loads(row['data'])
    if run['seed']!=seed:raise ValueError('Trận Xà Đạo đã thay đổi')
    data=self.status(account);data['pending']={'slot':'endless','data':row['data']};self._save(account,data)
    from .combat_prefetch import _cache
    entry=_cache(self.store).get((p['id'],seed))
    out=await asyncio.shield(entry[2]) if entry else await simulate_async({'team':run['team'],'smapId':run['smapId'],'seed':seed,'auto':True})
    data=self.status(account)
    if self.is_online(account):self._discard_pending(data);data.update(status='stopped',reason='Đã dừng khi đăng nhập');break
    if out['isWin']:
     records=out.get('records',{});first=records.get('1',{});second=records.get('2',{})
     if smap['mobZoneCount']==1:first,second={},first
     result=await endless.finish(self.store,account,{**args,'seed':seed,'manualRecordMap1':first,'manualRecordMap2':second,'tickNumber':out['tickNumber']})
     self._notify(p['userId'],result)
     data=self.status(account)
     data.update(wins=data['wins']+1,losses=0,floor=floor)
    else:
     # Remove only the exact run we created. A changed run belongs to someone else.
     with self.store.transaction():
      current=self.store.db.execute("SELECT data FROM pvp_runs WHERE player=? AND mode='endless'",(p['id'],)).fetchone()
      if not current or current['data']!=row['data']:raise ValueError('Trận Xà Đạo đã thay đổi')
      self.store.db.execute("DELETE FROM pvp_runs WHERE player=? AND mode='endless'",(p['id'],))
     from .combat_prefetch import finish as finish_prefetch
     finish_prefetch(self.store,p['id'],seed)
     data['losses']+=1
     if data['losses']>=data['lossLimit']:data.update(status='stopped',reason='Đạt ngưỡng thua liên tiếp')
    data.pop('pending',None)
    self._save(account,data)
    if data['status']!='running':break
    await asyncio.sleep(.2)
    data=self.status(account)
   if data.get('stopRequested') and data['status']=='running':data.update(status='stopped',reason='Người chơi dừng')
  except asyncio.CancelledError:
   data=self.status(account);self._discard_pending(data);data.update(status='interrupted',reason='Server dừng');raise
  except Exception as exc:
   data=self.status(account);self._discard_pending(data);data.update(status='error',reason=str(exc)[:300])
  finally:
   if data.get('mode')=='expedition':
    current=self.status(account)
    if current.get('status')!='running':data=current
   self._save(account,data)
 async def _run_expedition(self,account):
  data=self.status(account);p=self.store.player(account)
  if data.get('stopRequested'):
   data.update(status='stopped',reason='Người chơi dừng');self._save(account,data);return
  if not p.get('privateExpeditions',{}).get('expedition'):
   result=await expedition.handle(self.store,account,'logic.expeditionHandler.reset',{})
   self._notify(p['userId'],result)
  while not data.get('stopRequested'):
   p=self.store.player(account);state=p['expedition'];floor=state['passId']
   if floor>=expedition.cfg(False)['CHALLENGER_COUNT']:
    data.update(status='complete',reason='Đã hết cửa',floor=floor);self._save(account,data);return
   if state['status']==2:
    result=await expedition.handle(self.store,account,'logic.expeditionHandler.receive',{})
    self._notify(p['userId'],result);data=self.status(account);data['floor']=floor+1;self._save(account,data);continue
   result=expedition.begin(self.store,account,{'isSix':False,'teamIndexs':data['team'],'shipIdxs':data['ships']})
   seed=result['_temp']['seed'];row=self.store.db.execute("SELECT data FROM pvp_runs WHERE player=? AND mode='expedition:expedition'",(p['id'],)).fetchone()
   if not row:raise ValueError('Không tạo được trận viễn chinh')
   run=json.loads(row['data'])
   if run['seed']!=seed:raise ValueError('Trận viễn chinh đã thay đổi')
   data=self.status(account);data['pending']={'slot':'expedition:expedition','data':row['data']};self._save(account,data)
   from .battle_prefetch import _caches,identity
   payload={'mode':'expedition','team':run['team'],'defender':run['defender'],'seed':seed,'auto':True}
   entry=_caches.get(self.store,{}).get((p['id'],identity(payload)))
   out=await asyncio.shield(entry[1]) if entry else await simulate_async(payload)
   data=self.status(account)
   own_hp,own_mp=expedition.hpmp(out['attacker']);enemy_hp,enemy_mp=expedition.hpmp(out['defender'])
   args={'seed':seed,'isWin':out['isWin'],'tickNumber':out['tickNumber'],'manualRecordMap':out.get('records',{}),'selfHpMap':own_hp,'selfMpMap':own_mp,'challengerHpMap':enemy_hp,'challengerMpMap':enemy_mp}
   result=await expedition.challenge(self.store,account,False,args)
   self._notify(p['userId'],result)
   data=self.status(account)
   data.pop('pending',None)
   if out['isWin']:data.update(wins=data['wins']+1,losses=0)
   else:
    data['losses']+=1
    if data['losses']>=data['lossLimit']:data.update(status='stopped',reason='Đạt ngưỡng thua liên tiếp')
   self._save(account,data)
   if data['status']!='running':return
   await asyncio.sleep(.2);data=self.status(account)
  data.update(status='stopped',reason='Người chơi dừng');self._save(account,data)
 async def close(self):
  tasks=list(self.tasks.values())
  for task in tasks:task.cancel()
  if tasks:await asyncio.gather(*tasks,return_exceptions=True)
