import json,tempfile,unittest
from unittest.mock import patch
from pathlib import Path
from aiohttp.test_utils import TestClient,TestServer
from server.app import create_app
from server.inventory import insert
from server.protocol import package,packages
from server.storage import Store
class FastResponseSocketTests(unittest.IsolatedAsyncioTestCase):
 async def test_requires_selected_player_and_updates_over_socket(self):
  with tempfile.TemporaryDirectory() as d:
   app=create_app(d,admin_token='test');store=next(v for v in app.values() if isinstance(v,Store));store.register('tester','password');p=store.create_player(1,'Hero');p['coin']=10000000;insert(p,50010,140);store.save(p);_,token=store.login('tester','password')
   async with TestClient(TestServer(app)) as client:
    ws=await client.ws_connect('/');await ws.send_bytes(package(1,b'{"sys":{}}'));await ws.receive();await ws.send_bytes(package(2));await ws.receive()
    async def call(i,route,args):
     encoded=route.encode();body=json.dumps(args).encode();await ws.send_bytes(package(4,bytes([0,i,len(encoded)])+encoded+body))
     while True:
      msg=await ws.receive();kind,payload=list(packages(msg.data))[0]
      if kind==4 and payload[1]==i:return json.loads(payload[2:])
    await call(1,'connector.entryHandler.entry',{'token':token,'serverId':1})
    denied=await call(2,'logic.teamHandler.privateUpgradeAllToFive',{'preview':False});self.assertEqual(denied['code'],500);self.assertEqual(store.player(1)['team']['roles']['1']['star'],1)
    await call(3,'connector.playerHandler.entry',{'playerId':p['id']})
    preview=await call(4,'logic.teamHandler.privateUpgradeAllToFive',{'preview':True});self.assertEqual(preview['_temp']['starsGained'],4);self.assertEqual(store.player(1)['team']['roles']['1']['star'],1)
    with patch.object(store,'player',wraps=store.player) as calls:
     result=await call(5,'logic.teamHandler.privateUpgradeAllToFive',{'preview':False})
     self.assertEqual(calls.call_count,1)
    self.assertEqual(result['team']['roles']['1']['star'],5);self.assertEqual(store.player(1)['team']['roles']['1']['star'],5)
    state=store.player(1);insert(state,311,1);store.save(state)
    key=next(k for k,v in state['bag']['items'].items() if v['kindId']==311)
    with patch.object(store,'player',wraps=store.player) as calls:
     result=await call(6,'logic.playerHandler.useItem',{'bagIndex':key,'itemCount':1})
     self.assertEqual(calls.call_count,1)
    self.assertEqual(result['code'],200);self.assertTrue(result['_temp']['entityCountMap'])
    await ws.close()
