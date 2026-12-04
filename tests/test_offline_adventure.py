import asyncio,json,os,tempfile,unittest
from unittest.mock import patch
from aiohttp.test_utils import TestClient,TestServer
from server.app import create_app
from server.protocol import package,packages
from server.storage import Store

class OfflineAdventureTests(unittest.IsolatedAsyncioTestCase):
 async def test_existing_floor_is_checked_and_next_fight_uses_it(self):
  with tempfile.TemporaryDirectory() as folder:
   app=create_app(folder,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store));store.register('tester','password');p=store.create_player(1,'Hero');p['level']=100;p['endless']['topPassId']=1617;store.save(p);_,token=store.login('tester','password')
   async with TestClient(TestServer(app)) as client:
    payload={'token':token,'action':'startOffline','confirmed':True,'expectedFloor':0,'team':[1],'ships':[],'lossLimit':3}
    denied=await client.post('/user/autoAdventure',json=payload);self.assertEqual(denied.status,400)
    self.assertEqual(store.player(1)['endless']['topPassId'],1617)
    with patch('server.auto_adventure.endless.begin',side_effect=ValueError('test stop')) as begin:
     response=await client.post('/user/autoAdventure',json={**payload,'expectedFloor':1617});self.assertEqual(response.status,200)
     for _ in range(50):
      if begin.called:break
      await asyncio.sleep(.01)
     self.assertTrue(begin.called)
     from server.endless import maps
     self.assertEqual(maps()[begin.call_args.args[2]['smapId']]['no'],1618)
     self.assertEqual(store.player(1)['endless']['topPassId'],1617)
 async def test_confirmation_disconnects_and_login_cancels_run(self):
  with tempfile.TemporaryDirectory() as folder:
   app=create_app(folder,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store));store.register('tester','password');p=store.create_player(1,'Hero');p['level']=100;store.save(p);_,token=store.login('tester','password')
   started=asyncio.Event();wait=asyncio.Event()
   async def simulate(_):started.set();await wait.wait();return {'isWin':False}
   with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate):
    async with TestClient(TestServer(app)) as client:
     ws=await client.ws_connect('/');await ws.send_bytes(package(1,b'{"sys":{}}'));await ws.receive();await ws.send_bytes(package(2));await ws.receive()
     route=b'connector.entryHandler.entry';body=json.dumps({'token':token,'serverId':1}).encode();await ws.send_bytes(package(4,bytes([0,1,len(route)])+route+body));reply=list(packages((await ws.receive()).data))[0][1];self.assertEqual(json.loads(reply[2:])['code'],200)
     payload={'token':token,'action':'startOffline','expectedFloor':0,'team':[1],'ships':[],'lossLimit':3}
     denied=await client.post('/user/autoAdventure',json=payload);self.assertEqual(denied.status,400)
     pending=asyncio.create_task(client.post('/user/autoAdventure',json={**payload,'confirmed':True}));await ws.receive();response=await asyncio.wait_for(pending,5);self.assertEqual(response.status,200)
     await asyncio.wait_for(started.wait(),5)
     login=await client.post('/user/login',data={'name':'tester','password':'password'});self.assertEqual((await login.json())['code'],200)
     state=await (await client.post('/user/autoAdventure',json={'token':token,'action':'status'})).json();self.assertEqual(state['run']['status'],'stopped');self.assertIn('đăng nhập',state['run']['reason'])
     self.assertEqual(store.player(1)['endless']['topPassId'],0);self.assertIsNone(store.db.execute("SELECT * FROM pvp_runs WHERE mode='endless'").fetchone())
 async def test_connecting_with_existing_token_also_stops_offline(self):
  with tempfile.TemporaryDirectory() as folder:
   app=create_app(folder,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store));store.register('tester','password');p=store.create_player(1,'Hero');p['level']=100;store.save(p);_,token=store.login('tester','password')
   started=asyncio.Event();wait=asyncio.Event()
   async def simulate(_):started.set();await wait.wait();return {'isWin':False}
   with patch.dict(os.environ,{'DB2_COMBAT_PREFETCH':'0'}),patch('server.auto_adventure.simulate_async',new=simulate):
    async with TestClient(TestServer(app)) as client:
     response=await client.post('/user/autoAdventure',json={'token':token,'action':'startOffline','confirmed':True,'expectedFloor':0,'team':[1],'ships':[],'lossLimit':3});self.assertEqual(response.status,200);await asyncio.wait_for(started.wait(),5)
     ws=await client.ws_connect('/');await ws.send_bytes(package(1,b'{"sys":{}}'));await ws.receive();await ws.send_bytes(package(2));await ws.receive()
     route=b'connector.entryHandler.entry';body=json.dumps({'token':token,'serverId':1}).encode();await ws.send_bytes(package(4,bytes([0,1,len(route)])+route+body));reply=list(packages((await ws.receive()).data))[0][1];self.assertEqual(json.loads(reply[2:])['code'],200)
     state=await (await client.post('/user/autoAdventure',json={'token':token,'action':'status'})).json();self.assertEqual(state['run']['status'],'stopped');self.assertEqual(store.player(1)['endless']['topPassId'],0)
     await ws.close()
