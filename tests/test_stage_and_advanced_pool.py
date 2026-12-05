import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import adventure,gameplay,gacha_rotation,liveops,wish_rotation,summon_wish
from server.inventory import insert,entity
class StageAndAdvancedPoolTests(unittest.TestCase):
 def test_all_stage_items_and_exchange_drops_guaranteed(self):
  _,s=adventure.map_info(23001)
  with patch('server.adventure.secrets.randbelow',side_effect=[0,1,2]),patch('server.adventure.secrets.choice',return_value=151):
   r=adventure.reward_plan(s)
  self.assertEqual([(x['entityId'],x['count']) for x in r],[(50170,3),(121,1),(124,2),(151,3)])
 def test_default_custom_pools_and_first_and_pity_draws(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');insert(p,120,300);s.save(p)
   for pool in (202,203,204):
    entries=gacha_rotation.entries(s,pool);heroes=[r for r in entries if entity(r['entityId'])['type']=='role'];self.assertGreater(len(heroes),0)
    self.assertTrue(all(entity(x['entityId'])['classId'] in gacha_rotation.sss_classes() for x in heroes))
    p=s.player(1);p['point']['selectAdvancedIdx']=pool-202;p['point']['advancedTimes']=0;s.save(p)
    result=gameplay.draw(s,1,'advanced',100)
    for r in result['_temp']['dropList']:
     if entity(r['entityId'])['type']=='role':self.assertIn(entity(r['entityId'])['classId'],gacha_rotation.sss_classes())
    self.assertTrue(all(entity(result['_temp']['dropList'][i]['entityId'])['type']=='role' for i in (19,39,59,79,99)))
   self.assertTrue(any(entity(i)['classId'] not in gacha_rotation.sss_classes() for i in gameplay.pool_role_ids(102,[]) if entity(i)['type']=='role'))
   s.db.close()
 def test_limited_voucher_cannot_buy_package(self):
  from server import commerce
  from server.state import stack_count
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');p['bag']['items']={};p['bag']['lastIdx']=0;insert(p,1,10000);s.save(p);p=s.player(1)
   self.assertEqual(p['topUpPoint'],0);before=stack_count(p,1)
   with self.assertRaises(ValueError):commerce.purchase(p,'costTopUpPoint',{'goodsId':1},s)
   with self.assertRaises(ValueError):commerce.purchase(p,'costTopUpPoint2',{'goodsId':1},s)
   self.assertEqual(stack_count(p,1),before);s.save(p)
   commerce.handle(s,1,'logic.playerHandler.exchange2Buy',{'id':90152});p=s.player(1);self.assertEqual(stack_count(p,1),before-2500);self.assertEqual(stack_count(p,2),1000)
   commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':1});self.assertEqual(stack_count(s.player(1),2),998);s.db.close()
 def test_invalid_custom_and_wish_pool_are_filtered(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');low=100202;high=102204
   import json
   for row in ({'entityId':low,'count':1,'weight':4,'extra':{'star':1}},{'entityId':high,'count':1,'weight':1,'extra':{'star':3}}):s.db.execute('INSERT INTO pool_entries(pool,entity,data) VALUES(?,?,?)',(202,row['entityId'],json.dumps(row)))
   self.assertEqual([r['entityId'] for r in gacha_rotation.entries(s,202)],[high])
   classes=[entity(low)['classId'],entity(high)['classId']];liveops.put(s,summon_wish.KEY,{'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'classes':classes})
   effective=wish_rotation.effective(s,p);self.assertNotIn(classes[0],effective['classes']);self.assertIn(classes[1],effective['classes']);s.db.close()
