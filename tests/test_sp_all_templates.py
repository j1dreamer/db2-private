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

class SPX7ReferenceTests(unittest.TestCase):
 def test_rates_and_associated_hero_items(self):
  rows=sp_events.reference_pool(108004)
  self.assertEqual(len(rows),27);self.assertEqual(sum(x['weight'] for x in rows),10000)
  self.assertEqual([(x['entityId'],x['count'],x['weight']) for x in rows[:7]],[(108004,1,30),(102,100000,10),(730,1,50),(315,1,30),(314,1,60),(612,1,10),(50800,10,200)])
 def test_apply_to_current_and_future_preserves_state(self):
  with tempfile.TemporaryDirectory() as d:
   store=Store(Path(d)/'db');now=int(time.time());store.register('tester','password');p=store.create_player(1,'Tester');store.save(p)
   for i,start in enumerate((now-60,now+600)):
    b={**sp_events.defaults(108004),'id':'sp'+str(i),'start':start,'end':start+500,'enabled':True,'version':i}
    b['pool']=b['pool'][:6];b['heroReward']=[];sp_events.save(store,b)
   before=store.player(1);campaign=sp_events.state(before,sp_events.config(store)['banners'][0]);campaign.update(luck=33,times=45);store.save(before)
   sp_events.apply_reference_to_saved(store,{'version':2})
   config=sp_events.config(store)['banners'];self.assertEqual([len(b['pool']) for b in config],[27,27]);self.assertEqual(config[0]['heroReward'][0]['entityId'],612)
   state=store.player(1)['privateActivities']['spCampaigns']['sp0'];self.assertEqual((state['luck'],state['times']),(33,45));store.db.close()

class SPRepeatTierTests(unittest.TestCase):
 def test_pass_allows_several_columns_at_same_level(self):
  options=sp_events.defaults(107804)
  options['pass']=[{'target':x,'base':[{'entityId':20,'count':1}],'advanced':[{'entityId':102,'count':100}]} for x in [0,100,100,200,200,300]]
  b=sp_events.validate({**options,'id':'samelevel','start':1,'end':9999})
  self.assertEqual([x['target'] for x in b['pass']],[0,100,100,200,200,300])
