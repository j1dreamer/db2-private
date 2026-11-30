import json,tempfile,time,unittest
from pathlib import Path
from server.storage import Store
from server.progress_admin import change,info

class ProgressAdminTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.store=Store(Path(self.tmp.name)/'db');self.store.register('tester','password');self.store.create_player(1,'Tester');p=self.store.player(1);p['endless']['topPassId']=40;p['expedition']['prePassId']=7;p['expedition']['passId']=3;p['smapTimesMap']['3']={'301':{'1':2}};self.store.save(p)
 def tearDown(self):self.store.db.close();self.tmp.cleanup()
 def call(self,operation,**kw):
  with self.store.transaction():return change(self.store,{'player':1,'operation':operation,**kw})
 def test_limits_and_endless_no_rewards(self):
  p=self.store.player(1);bag=p['bag'];limits=info(p);self.assertEqual(limits['endlessMax'],3700);self.assertEqual(limits['expeditionMax'],13);self.assertEqual(limits['sixExpeditionMax'],12)
  with self.assertRaises(ValueError):self.call('endless_floor',value=3701)
  self.call('endless_floor',value=1);p=self.store.player(1);self.assertEqual(p['endless']['topPassId'],1);self.assertEqual(p['bag'],bag)
 def test_reset_attempts_and_expedition_limit(self):
  with self.assertRaises(ValueError):self.call('expedition_best',value=2)
  self.call('daily_stage_attempts',mapType=3);p=self.store.player(1);self.assertNotIn('3',p['smapTimesMap']);self.assertEqual(p['expedition']['prePassId'],7)
  self.call('expedition_daily');self.call('expedition_best',value=2);self.assertEqual(self.store.player(1)['expedition']['prePassId'],2)
 def test_reset_current_custom_event_claim_only(self):
  now=int(time.time());event={'id':'test','start':now-10,'end':now+100,'repeat':'none','enabled':True}
  self.store.db.execute('INSERT INTO events VALUES(?,?)',('test',json.dumps(event)))
  self.store.db.execute('INSERT INTO event_claims VALUES(?,?)',('test',1))
  self.store.db.execute('INSERT INTO event_tier_claims VALUES(?,?,?,?)',('test',1,'once',1))
  self.call('custom_event_claims',eventId='test')
  self.assertEqual(self.store.db.execute('SELECT count(*) FROM event_claims').fetchone()[0],0)
  self.assertEqual(self.store.db.execute('SELECT count(*) FROM event_tier_claims').fetchone()[0],0)
 def test_reset_builtin_claim_only(self):
  p=self.store.player(1);p['vip']['level']=1;self.store.save(p)
  from server import activities
  activities.claim_batch(self.store,1,['upgradeVip'],[0])
  self.assertEqual(self.store.player(1)['activity']['map']['upgradeVip']['rewards'][0]['status'],3)
  self.call('builtin_event_claims',eventId='upgradeVip')
  self.assertEqual(self.store.player(1)['activity']['map']['upgradeVip']['rewards'][0]['status'],2)
  with self.assertRaises(ValueError):self.call('builtin_event_claims',eventId='privateSpWish')
