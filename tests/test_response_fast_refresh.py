import tempfile,unittest,time
from pathlib import Path
from server.storage import Store
from server import tasks,liveops
from server.admin import Admin
from server.state import consume
class ResponseRefreshTest(unittest.TestCase):
 def test_task_counter_and_event_progress_match_full_refresh(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');self.addCleanup(s.db.close);s.register('tester','password');p=s.create_player(1,'Hero');s.player(1)
   tasks.increment(s,p['id'],'dailyUpgradeSkillTimes',3)
   result=s.player_for_response(1);full=s.player(1)
   self.assertEqual(result['task'],full['task'])
   self.assertEqual(liveops.progress_events(s,result),liveops.progress_events(s,full))
   self.assertEqual(s.player_for_response(1)['task'],full['task'])
 def test_event_progress_and_tiers_refresh_immediately(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');self.addCleanup(s.db.close);s.register('tester','password');p=s.create_player(1,'Hero');p['gem']=1000;s.save(p)
   admin=Admin(s,'token',lambda:[],lambda *a:None);now=int(time.time())
   admin.mutate({'action':'event_save','id':'TEST_SPEED','name':'Test','start':now-20,'end':now+3600,'enabled':True,'requirement':{'metric':'gem_spent','target':3},'rewards':[{'entityId':119,'count':1}],'extraTiers':[{'target':5,'rewards':[{'entityId':119,'count':2}]}]})
   p=s.player(1);self.assertEqual(p['activity']['map']['TEST_SPEED']['rewards'][0]['status'],1)
   consume(p,102,5);s.save(p)
   fast=s.player_for_response(1);self.assertEqual([x['status'] for x in fast['activity']['map']['TEST_SPEED']['rewards']],[2,2]);fast_progress=liveops.progress_events(s,fast)
   normal=s.player(1);self.assertEqual(liveops.progress_events(s,normal),fast_progress)
 def test_missing_player(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');self.addCleanup(s.db.close);self.assertIsNone(s.player_for_response(1000))
