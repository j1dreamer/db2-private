import json,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import liveops,summon_wish
from server.gameplay import draw,select_pool,rows
from server.inventory import insert
from server.state import stack_count

class WishTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Tester')
  self.cls=next(s['classId'] for s in rows('soul') if s['roleId'] in {r['kindId'] for r in rows('role')} and s['roleId']!=p['team']['roles']['1']['kindId'])
  self.cfg=summon_wish.validate({'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'classes':[self.cls]})
  liveops.put(self.s,summon_wish.KEY,self.cfg);insert(p,119,1);insert(p,120,80);self.s.save(p)
  entry={'entityId':101,'count':1,'weight':1,'extra':{}}
  self.s.db.execute('INSERT INTO pool_entries VALUES(?,?,?)',(202,101,json.dumps(entry)))
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_80th_is_guaranteed_and_only_advanced_counts(self):
  p=self.s.player(1);self.assertEqual(p['point']['advancedSpecialInfo']['classIds'],[self.cls])
  draw(self.s,1,'normal',1);self.assertEqual(self.s.player(1)['point']['advancedLuck'],0)
  p=self.s.player(1);p['point']['advancedLuck']=79;self.s.save(p)
  before=stack_count(p,120);result=draw(self.s,1,'advanced',1)
  self.assertEqual(result['_temp']['dropList'][0]['entityId'],summon_wish.role_map()[self.cls]);self.assertEqual(result['point']['advancedLuck'],0);self.assertEqual(stack_count(self.s.player(1),120),before-1)
 def test_displayed_probability_includes_base_pool(self):
  kind=summon_wish.role_map()[self.cls];row={'entityId':kind,'count':1,'weight':1,'extra':{'star':3}}
  self.s.db.execute('INSERT INTO pool_entries VALUES(?,?,?)',(202,kind,json.dumps(row)))
  p=self.s.player(1);shown=p['point']['advancedSpecialInfo']['baseRateMap'][str(self.cls)]*200
  self.assertAlmostEqual(shown,50.5,places=6)
 def test_switch_pool_refreshes_actual_probability(self):
  kind=summon_wish.role_map()[self.cls];row={'entityId':kind,'count':1,'weight':1,'extra':{'star':3}}
  self.s.db.execute('INSERT INTO pool_entries VALUES(?,?,?)',(203,kind,json.dumps(row)))
  p=self.s.player(1);p['gem']=1000;self.s.save(p)
  result=select_pool(self.s,1,'switchAdvancedPool',{'idx':1})
  self.assertAlmostEqual(result['point']['advancedSpecialInfo']['baseRateMap'][str(self.cls)]*200,100.0)
 def test_noneligible_selection_rejected(self):
  with self.assertRaises(ValueError):select_pool(self.s,1,'selectWishClassId',{'classId':-1})
 def test_hundred_draws_apply_pity_and_keep_remaining_luck(self):
  p=self.s.player(1);insert(p,120,20);self.s.save(p)
  with patch('server.summon_wish.decide',side_effect=lambda cfg,luck:luck+1>=cfg['maxLuck']):
   result=draw(self.s,1,'advanced',100)
  self.assertEqual(result['_temp']['dropList'][79]['entityId'],summon_wish.role_map()[self.cls]);self.assertEqual(result['point']['advancedLuck'],20)
 def test_actual_eng_wish_data_generator(self):
  import subprocess
  p=self.s.player(1)
  result=subprocess.run(['node','tests/fixtures/client_profile.cjs'],input=json.dumps({'profile':p,'checkWish':True,'checkTeam':True,'checkEvents':True}),text=True,capture_output=True)
  self.assertEqual(result.returncode,0,result.stderr)
  data=json.loads(result.stdout)['point'];self.assertEqual(data['data']['maxLuck'],80);self.assertEqual(data['wish']['classId'],self.cls)
 def test_admin_can_configure_wish_and_invalid_hero_is_rejected(self):
  from server.admin import Admin
  admin=Admin(self.s,'x',lambda:[],lambda:None);kind=summon_wish.role_map()[self.cls]
  admin.mutate({'action':'summon_wish_save','version':1,'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'heroes':[kind]})
  self.assertEqual(admin.gacha()['summonWish']['heroes'][0]['entityId'],kind)
  with self.assertRaises(ValueError):admin.mutate({'action':'summon_wish_save','version':2,'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'heroes':[119]})
 def test_all_wish_heroes_load_in_original_client(self):
  import subprocess
  cfg={**self.cfg,'classes':list(summon_wish.role_map())}
  liveops.put(self.s,summon_wish.KEY,summon_wish.validate(cfg));p=self.s.player(1)
  result=subprocess.run(['node','tests/fixtures/client_profile.cjs'],input=json.dumps({'profile':p,'checkWish':True,'checkWishAll':True,'checkTeam':True,'checkEvents':True}),text=True,capture_output=True)
  self.assertEqual(result.returncode,0,result.stderr)
 def test_client_dynamic_pool_controls(self):
  import subprocess
  result=subprocess.run(['node','tests/fixtures/wish_pool_controls.cjs'],text=True,capture_output=True)
  self.assertEqual(result.returncode,0,result.stderr)
 def test_failed_draw_does_not_charge(self):
  p=self.s.player(1);p['point']['advancedLuck']=79;self.s.save(p);before=stack_count(p,120)
  with patch('server.gameplay.add_reward',side_effect=ValueError('test')):
   with self.assertRaises(ValueError):draw(self.s,1,'advanced',1)
  self.assertEqual(stack_count(self.s.player(1),120),before);self.assertEqual(self.s.player(1)['point']['advancedLuck'],79)
