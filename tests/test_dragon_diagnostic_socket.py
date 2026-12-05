import json,tempfile,unittest,io
from contextlib import redirect_stdout
from unittest.mock import patch,AsyncMock
from pathlib import Path
from aiohttp.test_utils import TestClient,TestServer
from server.app import create_app
from server.inventory import insert
from server.protocol import package,packages
from server.storage import Store
class DragonDiagnosticSocketTests(unittest.IsolatedAsyncioTestCase):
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
    result=await call(5,'logic.teamHandler.privateUpgradeAllToFive',{'preview':False});self.assertEqual(result['team']['roles']['1']['star'],5);self.assertEqual(store.player(1)['team']['roles']['1']['star'],5)
    log=io.StringIO()
    with redirect_stdout(log),patch('server.endless.handle',new_callable=AsyncMock,side_effect=ValueError('Kết quả không khớp')):
     error=await call(7,'logic.endlessHandler.pass',{'bmapId':409,'smapId':40901})
    self.assertEqual(error['code'],500);self.assertIn('ENDLESS rejected bmap=409 smap=40901 reason=Kết quả không khớp',log.getvalue())
    await ws.close()
