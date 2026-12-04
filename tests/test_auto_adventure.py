import asyncio,os,tempfile,unittest
from pathlib import Path
from unittest.mock import AsyncMock,patch
from server.storage import Store
from server.auto_adventure import AutoAdventure

class AutoAdventureTests(unittest.IsolatedAsyncioTestCase):
 async def asyncSetUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.store=Store(Path(self.tmp.name)/'db');self.store.register('tester','password');p=self.store.create_player(1,'Tester');p['level']=100;self.store.save(p)
 async def asyncTearDown(self):
  if hasattr(self,'auto'):await self.auto.close()
  self.store.db.close();self.tmp.cleanup()
 async def test_arena_team_is_loaded_and_endless_stops_at_5000(self):
  self.auto=AutoAdventure(self.store);team=self.auto.arena_team(1)
  self.assertEqual(team['team'],['1']);self.assertEqual(team['heroes'][0]['idx'],'1')
  with patch('server.auto_adventure.endless.top',return_value=5000):
   with self.assertRaisesRegex(ValueError,'5000'):self.auto.start(1,team['team'],team['ships'],3)
  self.assertNotIn(1,self.auto.tasks)
 async def test_automatic_run_never_begins_floor_5001(self):
  self.auto=AutoAdventure(self.store)
  with patch('server.auto_adventure.endless.top',side_effect=[4999,5000]),patch('server.auto_adventure.endless.begin') as begin:
   self.auto.start(1,[1],[],3);await asyncio.wait_for(self.auto.tasks[1],timeout=3)
  self.assertEqual(self.auto.status(1)['status'],'complete');self.assertEqual(self.auto.status(1)['floor'],5000);begin.assert_not_called()
 async def test_offline_only_and_login_interrupts_pending_fight(self):
  online={'value':True};self.auto=AutoAdventure(self.store,is_online=lambda _:online['value'])
  with self.assertRaisesRegex(ValueError,'thoát game'):self.auto.start(1,[1],[],3)
  online['value']=False;started=asyncio.Event();wait=asyncio.Event()
  async def simulate(_):started.set();await wait.wait();return {'isWin':False}
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3);await asyncio.wait_for(started.wait(),timeout=5)
   self.assertIsNotNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
   online['value']=True;await self.auto.stop_for_login(1)
  self.assertEqual(self.auto.status(1)['status'],'stopped');self.assertIn('đăng nhập',self.auto.status(1)['reason']);self.assertIsNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
  self.assertEqual(self.store.player(1)['endless']['topPassId'],0)
 async def test_offline_rejects_other_modes(self):
  self.auto=AutoAdventure(self.store)
  with self.assertRaisesRegex(ValueError,'chỉ hỗ trợ Xà Đạo'):self.auto.start(1,[1],[],3,'expedition')
 async def test_consecutive_losses_stop_and_do_not_consume_floor(self):
  self.auto=AutoAdventure(self.store)
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=AsyncMock(return_value={'isWin':False})):
   self.auto.start(1,[1],[],3)
   await asyncio.wait_for(self.auto.tasks[1],timeout=5)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped');self.assertEqual(state['losses'],3);self.assertEqual(self.store.player(1)['endless']['topPassId'],0)
  self.assertIsNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
 async def test_running_job_rejected_and_stop_is_saved(self):
  self.auto=AutoAdventure(self.store);wait=asyncio.Event()
  async def simulate(_):await wait.wait();return {'isWin':False}
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3);await asyncio.sleep(.01)
   with self.assertRaises(ValueError):self.auto.start(1,[1],[],3)
   self.assertTrue(self.auto.stop(1)['stopRequested']);wait.set();await asyncio.wait_for(self.auto.tasks[1],timeout=5)
  self.assertEqual(self.auto.status(1)['status'],'stopped')
 async def test_shutdown_removes_only_owned_pending_battle(self):
  self.auto=AutoAdventure(self.store);wait=asyncio.Event()
  async def simulate(_):await wait.wait();return {'isWin':False}
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3);await asyncio.sleep(.5)
   self.assertIsNotNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
   await self.auto.close()
  self.assertEqual(self.auto.status(1)['status'],'interrupted')
  self.assertIsNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
 @unittest.skip('Treo offline chỉ hỗ trợ Xà Đạo')
 async def test_expedition_losing_attempts_use_authoritative_settlement(self):
  self.auto=AutoAdventure(self.store)
  async def simulate(payload):
   return {'isWin':False,'tickNumber':5,'records':{},'attacker':payload['team'],'defender':payload['defender']}
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'1'}),patch('server.battle_prefetch.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3,'expedition')
   await asyncio.wait_for(self.auto.tasks[1],timeout=8)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['losses'],3)
  self.assertEqual(self.store.player(1)['expedition']['passId'],0)
 async def test_endless_win_settles_once_and_stop_keeps_reward(self):
  self.auto=AutoAdventure(self.store)
  async def simulate(payload):return {'isWin':True,'tickNumber':5,'records':{}}
  def flush():self.auto.stop(1)
  self.auto.flush=flush
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'1'}),patch('server.combat_prefetch.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3)
   await asyncio.wait_for(self.auto.tasks[1],timeout=8)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
  self.assertEqual(self.store.player(1)['endless']['topPassId'],1)
  self.assertIsNone(self.store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
 @unittest.skip('Treo offline chỉ hỗ trợ Xà Đạo')
 async def test_expedition_win_opens_chest_then_can_stop(self):
  self.auto=AutoAdventure(self.store);notifications=[]
  async def simulate(payload):return {'isWin':True,'tickNumber':5,'records':{},'attacker':payload['team'],'defender':payload['defender']}
  def flush():
   notifications.append(1)
   if len(notifications)==3:self.auto.stop(1)
  self.auto.flush=flush
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'1'}),patch('server.battle_prefetch.simulate_async',new=simulate):
   self.auto.start(1,[1],[],3,'expedition');await asyncio.wait_for(self.auto.tasks[1],timeout=8)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
  self.assertEqual(self.store.player(1)['expedition']['passId'],1)
 async def test_real_engine_endless_win_settles_once(self):
  from server.battle import simulate
  p=self.store.player(1);p['team']['roles']['1']['attr'].update(hp=10**9,atk=10**8);self.store.save(p)
  self.auto=AutoAdventure(self.store);self.auto.flush=lambda:self.auto.stop(1)
  async def real(payload):return simulate(payload)
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0','DB2_BATTLE_PERSISTENT':'0'}),patch('server.auto_adventure.simulate_async',new=real),patch('server.combat_prefetch.simulate_async',new=real):
   self.auto.start(1,[1],[],3);await asyncio.wait_for(self.auto.tasks[1],timeout=30)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
  self.assertEqual(self.store.player(1)['endless']['topPassId'],1)
 @unittest.skip('Treo offline chỉ hỗ trợ Xà Đạo')
 async def test_real_engine_expedition_win_receives_chest(self):
  from server.battle import simulate
  p=self.store.player(1);p['team']['roles']['1']['attr'].update(hp=10**9,atk=10**8);self.store.save(p)
  self.auto=AutoAdventure(self.store);notifications=[]
  def flush():
   notifications.append(1)
   if len(notifications)==3:self.auto.stop(1)
  self.auto.flush=flush
  async def real(payload):return simulate(payload)
  with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0','DB2_BATTLE_PERSISTENT':'0'}),patch('server.auto_adventure.simulate_async',new=real),patch('server.battle_prefetch.simulate_async',new=real):
   self.auto.start(1,[1],[],3,'expedition');await asyncio.wait_for(self.auto.tasks[1],timeout=30)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
  self.assertEqual(self.store.player(1)['expedition']['passId'],1)
 async def test_real_async_worker_is_used_for_endless(self):
  p=self.store.player(1);p['team']['roles']['1']['attr'].update(hp=10**9,atk=10**8);self.store.save(p)
  self.auto=AutoAdventure(self.store);self.auto.flush=lambda:self.auto.stop(1)
  self.auto.start(1,[1],[],3)
  await asyncio.wait_for(self.auto.tasks[1],timeout=30)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
 @unittest.skip('Treo offline chỉ hỗ trợ Xà Đạo')
 async def test_real_async_worker_is_used_for_expedition(self):
  p=self.store.player(1);p['team']['roles']['1']['attr'].update(hp=10**9,atk=10**8);self.store.save(p)
  self.auto=AutoAdventure(self.store);notifications=[]
  def flush():
   notifications.append(1)
   if len(notifications)==3:self.auto.stop(1)
  self.auto.flush=flush;self.auto.start(1,[1],[],3,'expedition')
  await asyncio.wait_for(self.auto.tasks[1],timeout=30)
  state=self.auto.status(1);self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1)
  self.assertEqual(self.store.player(1)['expedition']['passId'],1)

class AutoAdventureApiTests(unittest.IsolatedAsyncioTestCase):
 async def test_account_session_is_required_and_run_is_scoped(self):
  from aiohttp.test_utils import TestClient,TestServer
  from server.app import create_app
  with tempfile.TemporaryDirectory() as folder:
   app=create_app(folder,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store))
   store.register('tester','password');p=store.create_player(1,'Tester');p['level']=100;store.save(p);_,token=store.login('tester','password')
   async with TestClient(TestServer(app)) as client:
    r=await client.post('/user/autoAdventure',json={'token':'wrong','action':'status'});self.assertEqual(r.status,401)
    r=await client.post('/user/autoAdventure',json={'token':token,'action':'status'});self.assertEqual((await r.json())['run']['status'],'idle')
    r=await client.post('/user/autoAdventure',json={'token':token,'action':'start','team':[999],'lossLimit':3,'mode':'endless'});self.assertEqual(r.status,400)
 async def test_start_progress_and_stop_through_player_api(self):
  from aiohttp.test_utils import TestClient,TestServer
  from server.app import create_app
  with tempfile.TemporaryDirectory() as folder:
   app=create_app(folder,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store))
   store.register('tester','password');p=store.create_player(1,'Tester');p['level']=100;store.save(p);_,token=store.login('tester','password')
   calls=[]
   async def simulate(payload):
    calls.append(payload);return {'isWin':len(calls)<3,'tickNumber':5,'records':{}}
   with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate),patch('server.combat_prefetch.simulate_async',new=simulate):
    async with TestClient(TestServer(app)) as client:
     r=await client.post('/user/autoAdventure',json={'token':token,'action':'startOffline','confirmed':True,'expectedFloor':0,'team':[1],'ships':[],'lossLimit':1,'mode':'endless'});self.assertEqual(r.status,200)
     state={}
     for _ in range(80):
      await asyncio.sleep(.05);r=await client.post('/user/autoAdventure',json={'token':token,'action':'status'});state=(await r.json())['run']
      if state['status']!='running':break
     self.assertEqual(state['status'],'stopped',state);self.assertEqual(state['wins'],1);self.assertEqual(state['losses'],1);self.assertNotIn('pending',state)
     self.assertEqual(store.player(1)['endless']['topPassId'],1)
