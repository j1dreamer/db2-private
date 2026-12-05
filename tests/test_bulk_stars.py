import copy,tempfile,unittest
from pathlib import Path
from server.storage import Store
from server.profile import character
from server.inventory import insert
from server.state import stack_count
from server import team_actions,progression
ROUTE='logic.teamHandler.privateUpgradeAllToFive'
class BulkStarTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Hero');p['coin']=100000000
  p['team']['roles']['2']=character(100202,2,1);p['team']['roles']['3']=character(100302,3,6);p['team']['roles']['4']=character(100502,4,1)
  for role in p['team']['roles'].values():progression.learn_skills(role)
  insert(p,50010,140);insert(p,50020,20);insert(p,50030,1000);self.s.save(p)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def call(self,preview):return team_actions.handle(self.s,1,ROUTE,{'preview':preview})
 def test_preview_is_read_only_then_commit_uses_exact_cost_and_never_breaks(self):
  before=self.s.player(1);expected_coin=sum(x['coin'] for x in progression.rules()['starCosts'][1:5])+progression.rules()['starCosts'][1]['coin']
  preview=self.call(True);summary=preview['_temp'];self.assertEqual((summary['roleCount'],summary['starsGained'],summary['soulSpent'],summary['coinSpent']),(2,5,160,expected_coin))
  after=self.s.player(1);self.assertEqual(after['team'],before['team']);self.assertEqual(after['bag'],before['bag']);self.assertEqual(after['coin'],before['coin'])
  applied=self.call(False);self.assertEqual(applied['_temp']['starsGained'],5);p=self.s.player(1)
  self.assertEqual([p['team']['roles'][str(i)]['star'] for i in range(1,5)],[5,2,6,1]);self.assertEqual(p['coin'],before['coin']-expected_coin)
  self.assertEqual((stack_count(p,50010),stack_count(p,50020),stack_count(p,50030)),(0,0,1000));self.assertEqual(self.call(False)['_temp']['roleCount'],0)
  self.assertEqual(sum(r['count'] for r in p['privateRoleInvestments']['1'] if r['kindId']==50010),140)
 def test_shortage_skips_without_consuming_any_material(self):
  p=self.s.player(1);p['coin']=0;self.s.save(p);before=self.s.player(1);result=self.call(False);after=self.s.player(1)
  self.assertEqual(result['_temp']['roleCount'],0);self.assertEqual(after['team'],before['team']);self.assertEqual(after['bag'],before['bag'])
 def test_invalid_preview_rejected(self):
  with self.assertRaises(ValueError):team_actions.handle(self.s,1,ROUTE,{'preview':'false'})
