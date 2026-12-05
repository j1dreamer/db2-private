import json,tempfile,unittest,io
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch,AsyncMock
from server.storage import Store
from server import endless
from server.profile import character,table
from server.rules import constants

class DragonCollectionPersistenceTests(unittest.IsolatedAsyncioTestCase):
 async def test_three_difficulties_store_progress_and_award_once(self):
  with tempfile.TemporaryDirectory() as d:
   path=Path(d)/'db';s=Store(path);self.addCleanup(s.db.close);s.register('tester','password');p=s.create_player(1,'Hero');p['level']=100;s.save(p)
   for count,bmap in enumerate((409,410,411),1):
    p=s.player(1);theme=(p['endless']['fruitMapUseRolesNo']-1)%5+1
    allowed=constants('server.DOUBLE_BATTLE.CONSTS.THEME_ROLE_CLASS_IDS_MAP')[str(theme)];p['team']['roles']={}
    for idx,cls in enumerate(allowed[:5],1):
     kind=next(r['kindId'] for r in table('role') if r['classId']==cls);p['team']['roles'][str(idx)]=character(kind,idx)
    s.save(p);smap=next(r for r in endless.maps().values() if r['bmapId']==bmap and r['no']==1)
    args={'bmapId':bmap,'smapId':smap['kindId'],'teamIndexs':[1,2,3,4,5],'shipIdxs':[]}
    with patch('server.combat_prefetch.begin'):
     begin=endless.begin(s,1,args)
    self.assertEqual(s.player(1)['endless']['fruitMapChallengeTimes'],count)
    finish={**args,'seed':begin['_temp']['seed'],'manualRecordMap1':{},'manualRecordMap2':{},'tickNumber':10}
    if count==1:
     log=io.StringIO()
     with redirect_stdout(log),patch('server.combat_prefetch.outcome',new_callable=AsyncMock,return_value=({'isWin':False,'tickNumber':8},False)):
      with self.assertRaisesRegex(ValueError,'engine server'):await endless.finish(s,1,finish)
     self.assertIn('ENDLESS replay bmap=409',log.getvalue());self.assertIn('clientTick=10',log.getvalue())
     self.assertEqual(s.player(1)['endless']['otherTopPassIdMap'].get(str(bmap),0),0)
    with patch('server.combat_prefetch.outcome',new_callable=AsyncMock,return_value=({'isWin':True,'tickNumber':10},False)):
     result=await endless.finish(s,1,finish)
     with self.assertRaises(ValueError):await endless.finish(s,1,finish)
    self.assertEqual(result['endless']['otherTopPassIdMap'][str(bmap)],1)
    persisted=json.loads(s.db.execute('SELECT data FROM players WHERE account=1').fetchone()[0]);self.assertEqual(persisted['endless']['otherTopPassIdMap'][str(bmap)],1);self.assertEqual(persisted['endless']['fruitMapUseRolesNo'],count+1)
