import tempfile,time,unittest
from pathlib import Path
from server import sp_events
from server.admin import Admin
from server.storage import Store
from server.inventory import entity
from server.profile import character

class SPAllTemplatesTests(unittest.TestCase):
 def test_all_twenty_templates_match_original_titles_tickets_and_roles(self):
  catalog=sp_events.role_catalog();self.assertEqual(len(catalog),20)
  for item in catalog:
   with self.subTest(role=item['roleId']):
    d=sp_events.defaults(item['roleId']);body={**d,'id':'sample','start':100,'end':200,'enabled':True};b=sp_events.validate(body)
    self.assertEqual(b['ticketId'],item['ticketId']);self.assertEqual(b['pool'][0]['entityId'],item['roleId'])
    self.assertEqual(b['heroReward'][0]['entityId'],item['titleId']);self.assertIn('SP活动',entity(item['titleId'])['desc'])
    self.assertEqual(b['login'][3]['base'][0]['entityId'],item['soulId'])
    self.assertEqual([x['limit'] for x in b['offers']],[1,1,3,6,999])
    self.assertEqual(b['pass'][0]['target'],0)
  self.assertEqual(next(r for r in catalog if r['classId']==78)['titleId'],610)
 def test_promoted_hero_can_claim_title_and_schedule_is_explicit(self):
  with tempfile.TemporaryDirectory() as d:
   store=Store(Path(d)/'db');store.register('tester','password');p=store.create_player(1,'Tester');p['team']['roles']['2']=character(107805,2);store.save(p)
   role=107804;now=int(time.time());b={**sp_events.defaults(role),'id':'ss4','start':now-5,'end':now+200,'enabled':True,'version':0};sp_events.save(store,b)
   row=store.player(1)['activity']['map']['spEvent_ss4_heroReward'];self.assertEqual(row['rewards'][0]['status'],2)
   self.assertEqual(sp_events.config(store)['banners'][0]['heroReward'][0]['entityId'],610)
   store.db.close()
