import datetime,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import dream_rotation,liveops,activities
from server.inventory import entity,insert
from server.item_actions import description

class DreamRotationTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('user','password');p=self.s.create_player(1,'Hero');insert(p,95,1);self.s.save(p)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_broad_separate_pools_rotate_weekly_and_award_the_preview(self):
  cfg=dream_rotation.config(self.s);self.assertGreater(len(cfg['heroes']),40);self.assertGreater(len(cfg['artifacts']),40)
  now=1800000000
  with patch('time.time',return_value=now):
   p=self.s.player(1);rewards=p['activity']['dream']['activityItem']['rewardMap'];first=description(rewards['1'])[0]
   self.assertEqual(entity(first['entityId'])['type'],'artifactFragment');self.assertIn(first['entityId'],cfg['artifacts'])
   result=activities.handle(self.s,1,'logic.playerHandler.dreamRoll',{'diyPoint':1});self.assertEqual(result['_temp']['entityCountMap'][str(first['entityId'])],first['count'])
  with patch('time.time',return_value=now+604800):
   next_reward=description(self.s.player(1)['activity']['dream']['activityItem']['rewardMap']['1'])[0]
   self.assertNotEqual(first['entityId'],next_reward['entityId'])
 def test_validate_rejects_mixed_pool_types(self):
  cfg=dream_rotation.defaults()
  self.assertEqual(dream_rotation.validate(cfg),cfg)
  with self.assertRaises(ValueError):dream_rotation.validate({**cfg,'heroes':[cfg['artifacts'][0]]})
 def test_other_categories_use_distinct_pools_and_quantities(self):
  p=self.s.player(1);p['activity']['dream']['activityItem']['rewardMap']={'1':'341x1','2':'101x5','3':'20001x5'}
  dream_rotation.apply(self.s,p,now=1800000000);board=p['activity']['dream']['activityItem']['rewardMap']
  self.assertEqual(entity(description(board['1'])[0]['entityId'])['type'],'box')
  self.assertEqual(entity(description(board['2'])[0]['entityId'])['type'],'money')
  self.assertEqual(entity(description(board['3'])[0]['entityId'])['type'],'consumables')
 def test_rotation_changes_at_monday_midnight_in_vietnam(self):
  zone=datetime.timezone(datetime.timedelta(hours=7));monday=datetime.datetime(2026,12,7,0,0,tzinfo=zone).timestamp()
  with patch('time.time',return_value=monday-1):before=self.s.player(1)['activity']['dream']['activityItem']['rewardMap']['1']
  with patch('time.time',return_value=monday):current=self.s.player(1)['activity']['dream']['activityItem']['rewardMap']['1']
  with patch('time.time',return_value=monday+86400):tomorrow=self.s.player(1)['activity']['dream']['activityItem']['rewardMap']['1']
  self.assertNotEqual(before,current);self.assertEqual(current,tomorrow)
