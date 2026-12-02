import tempfile,time,unittest
from pathlib import Path
from server.storage import Store
from server import sp_events,activities
from server.state import stack_count

class ScreenshotFlowTests(unittest.TestCase):
 def test_base_and_elite_claim_independently_and_match_reference(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;s.save(p)
   now=int(time.time());b={**sp_events.defaults(108004),'id':'example','start':now-10,'end':now+3600,'enabled':True,'version':0};sp_events.save(s,b)
   p=s.player(1);state=sp_events.state(p,b);state['passUnlocked']=True;state['passFilled']=100;s.save(p)
   p=s.player(1);base='spEvent_example_pass';elite='spEvent_example_passAdvanced'
   self.assertEqual(p['activity']['map'][base]['rewards'][1]['status'],2)
   self.assertEqual(p['activity']['map'][elite]['rewards'][1]['status'],2)
   old=stack_count(p,313);activities.claim_batch(s,1,[elite],[1]);self.assertEqual(stack_count(s.player(1),313),old+2)
   with self.assertRaises(ValueError):activities.claim_batch(s,1,[elite],[1])
   activities.claim_batch(s,1,[base],[1]);self.assertTrue(s.player(1)['privateActivities']['spCampaigns']['example']['claims'][base])
   s.db.close()
 def test_full_reference_keeps_prices_and_refuses_claimed_rows(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Tester');s.save(p)
   now=int(time.time());b={**sp_events.defaults(108004),'id':'change','start':now-10,'end':now+3600,'enabled':True,'version':0};b['offers']=b['offers'][:1];b['offers'][0]['costGem']=777;b['pass']=b['pass'][:1];sp_events.save(s,b)
   sp_events.apply_full_reference_to_saved(s,{'version':1});saved=sp_events.config(s)['banners'][0]
   self.assertEqual(len(saved['pass']),10);self.assertEqual(len(saved['offers']),5);self.assertEqual(saved['offers'][0]['costGem'],777)
   p=s.player(1);state=sp_events.state(p,saved);state['claims']['spEvent_change_pass']=[0];s.save(p)
   with self.assertRaisesRegex(ValueError,'đã có người nhận'):sp_events.apply_full_reference_to_saved(s,{'version':2})
   self.assertEqual(sp_events.config(s)['banners'][0],saved);s.db.close()
