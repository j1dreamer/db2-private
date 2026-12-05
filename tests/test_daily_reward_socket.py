import json,tempfile,unittest
from aiohttp.test_utils import TestClient,TestServer
from server.app import create_app
from server.protocol import package,packages
from server.storage import Store
class DailyRewardSocketTests(unittest.IsolatedAsyncioTestCase):
 async def test_native_string_milestone_reward_and_replay(self):
  with tempfile.TemporaryDirectory() as d:
   app=create_app(d,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store));store.register('tester','password');p=store.create_player(1,'Hero');p['task']['dailyActivePoint']=45;store.save(p);_,token=store.login('tester','password')
   async with TestClient(TestServer(app)) as client:
    ws=await client.ws_connect('/');await ws.send_bytes(package(1,b'{"sys":{}}'));await ws.receive();await ws.send_bytes(package(2));await ws.receive()
    async def call(i,route,args):
     r=route.encode();await ws.send_bytes(package(4,bytes([0,i,len(r)])+r+json.dumps(args).encode()))
     while True:
      msg=await ws.receive();kind,payload=list(packages(msg.data))[0]
      if kind==4 and payload[1]==i:return json.loads(payload[2:])
    await call(1,'connector.entryHandler.entry',{'token':token,'serverId':1});await call(2,'connector.playerHandler.entry',{'playerId':p['id']})
    r=await call(3,'logic.playerHandler.receiveTaskActiveAward',{'type':'daily','point':'30'});self.assertEqual(r['code'],200);self.assertEqual(r['_temp']['entityCountMap']['121'],30)
    again=await call(4,'logic.playerHandler.receiveTaskActiveAward',{'type':'daily','point':'30'});self.assertEqual(again['code'],500)
    await ws.close()
