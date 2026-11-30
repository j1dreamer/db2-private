import tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server.admin import Admin
from server import liveops,activities
from server.state import stack_count

class EventSnapshotMetricsTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');self.s.create_player(1,'Tester');self.admin=Admin(self.s,'x',lambda:[],lambda *a:None);self.now=int(time.time())
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def make_event(self,metric,target,repeat='none'):
  body={'action':'event_save','id':'TEST_'+metric,'name':'Test','start':self.now-30,'end':self.now+3600,'repeat':repeat,'enabled':True,'requirement':{'metric':metric,'target':target},'rewards':[{'entityId':119,'count':1}],'extraTiers':[{'target':target+1,'rewards':[{'entityId':119,'count':2}]}]};self.admin.mutate(body);return body
 def test_progress_reads_authoritative_profile_values(self):
  p=self.s.player(1);p['endless']['topPassId']=42;p['power']=2_000_000_000;p['level']=100;p['vip']['level']=5;p['expedition'].update(prePassId=11,preSixPassId=8);self.s.save(p)
  for metric,target in [('endless_floor',42),('combat_power',2_000_000_000),('player_level',100),('vip_level',5),('expedition_floor',11),('six_expedition_floor',8)]:
   with self.subTest(metric=metric):
    body=self.make_event(metric,target);p=self.s.player(1);self.assertEqual(liveops.event_progress(self.s,p,body),target);entries=p['activity']['map'][body['id']]['rewards'];self.assertEqual([x['status'] for x in entries],[2,1]);before=stack_count(p,119);activities.claim_batch(self.s,1,[body['id']],[0]);self.assertEqual(stack_count(self.s.player(1),119),before+1)
    with self.assertRaises(ValueError):activities.claim_batch(self.s,1,[body['id']],[1])
 def test_current_power_drop_is_rechecked_and_not_historical_peak(self):
  body=self.make_event('combat_power',300);p=self.s.player(1);p['power']=500;self.s.save(p);self.assertEqual(self.s.player(1)['activity']['map'][body['id']]['rewards'][0]['status'],2);p=self.s.player(1);p['power']=200;self.s.save(p);self.assertEqual(self.s.player(1)['activity']['map'][body['id']]['rewards'][0]['status'],1)
  with self.assertRaises(ValueError):activities.claim_batch(self.s,1,[body['id']],[0])
 def test_old_progress_counts_in_new_period_but_claims_reset(self):
  body=self.make_event('endless_floor',10,'daily');p=self.s.player(1);p['endless']['topPassId']=10;self.s.save(p);activities.claim_batch(self.s,1,[body['id']],[0])
  with patch('time.time',return_value=self.now+86400):
   p=self.s.player(1);self.assertEqual(p['activity']['map'][body['id']]['rewards'][0]['status'],2);activities.claim_batch(self.s,1,[body['id']],[0])
