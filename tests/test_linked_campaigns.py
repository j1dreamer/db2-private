import json,subprocess,time,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import liveops,activities,commerce,economy,sp_events
from server.admin import Admin
from server.inventory import insert
from server.state import stack_count
from server.profile import character

class LinkedCampaignTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Tester');p.update(level=80,gem=10000);self.s.save(p);self.admin=Admin(self.s,'x',lambda:[],lambda *a:None);self.now=int(time.time())
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_dice_shop_and_exchange_follow_dream_window_and_limits(self):
  rows=[]
  for row in commerce.EXCHANGES['privateRuins']['list']:
   rows.append({'id':row['id'],'price':row['price'],'maxBuyTimes':row['maxBuyTimes'],'rewards':[{'entityId':row['entityId'],'count':row['count']} ]})
  economy.save(self.s,{'section':'exchanges','name':'privateRuins','moneyId':93,'enabled':True,'limitPeriod':'event','schedule':{'start':self.now-500,'end':self.now+5000},'rows':rows})
  options=next(t for t in self.admin.templates() if t['id']=='dream')['options'];options.update(linkDiceShop=True,linkRuins=True)
  self.admin.mutate({'action':'activity_config','id':'dream','enabled':True,'version':0,'options':options,'schedule':{'start':self.now-60,'end':self.now+600}})
  p=self.s.player(1);insert(p,93,2000);self.s.save(p)
  self.assertTrue(p['activity']['map']['privateDreamDiceShop']['isDream']);self.assertEqual(p['activity']['map']['privateDreamDiceShop']['start_time'],(self.now-60)*1000)
  fixture=Path(__file__).parent/'fixtures/client_profile.cjs';result=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkEvents':True,'checkTeam':True}),text=True,capture_output=True);self.assertEqual(result.returncode,0,result.stderr);views=json.loads(result.stdout)['eventViews'];names=[x['name'] for x in views['dream']['activitys']];self.assertIn('privateDreamDiceShop',names);self.assertIn('Ancient Ruins Exchange',names)
  before=stack_count(p,94);commerce.handle(self.s,1,'logic.playerHandler.buyGemGoods',{'id':5,'costGem':50});p=self.s.player(1);self.assertEqual(stack_count(p,94),before+1);self.assertEqual(p['activity']['map']['privateDreamDiceShop']['rewards'][0]['buyTimes'],1)
  commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':1})
  with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':1})
  with patch('time.time',return_value=self.now+601):
   p=self.s.player(1);self.assertNotIn('privateDreamDiceShop',p['activity']['map']);self.assertFalse(economy.active(economy.goods(self.s)[5]));self.assertFalse(economy.active(economy.exchanges(self.s)['privateRuins']))
   with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.buyGemGoods',{'id':5,'costGem':50})
   with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':2})
 def test_guild_exchange_never_appears_as_dream_exchange(self):
  p=self.s.player(1)
  self.assertFalse(p['activity']['exchangeMap']['1']['isDreamExchange'])
  self.assertFalse(p['activity']['exchangeMap']['2']['isDreamExchange'])
 def test_closed_dream_mission_is_not_shown(self):
  self.admin.mutate({'action':'activity_config','id':'dreamRollQuest','enabled':False,'version':0})
  self.assertNotIn('dreamRollQuest',self.s.player(1)['activity']['map'])
  self.admin.mutate({'action':'activity_config','id':'dreamRollQuest','enabled':True,'version':1})
  self.assertIn('dreamRollQuest',self.s.player(1)['activity']['map'])
 def test_home_generator_with_empty_dreamland_and_no_dice(self):
  self.admin.mutate({'action':'activity_config','id':'dreamRollQuest','enabled':False,'version':0})
  p=self.s.player(1)
  p['bag']['items']={key:item for key,item in p['bag']['items'].items() if item['kindId'] not in (94,95)}
  self.s.save(p)
  fixture=Path(__file__).parent/'fixtures/client_profile.cjs'
  for enabled in (True,False):
   if not enabled:self.admin.mutate({'action':'activity_config','id':'dream','enabled':False,'version':0})
   p=self.s.player(1)
   result=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkEvents':True,'checkHome':True}),text=True,capture_output=True)
   self.assertEqual(result.returncode,0,result.stderr)
   view=json.loads(result.stdout)
   self.assertFalse(view['home']['isMarkDreamActivity'])
   self.assertEqual(view['eventViews']['dream']['activitys'],[])
 def test_title_reward_requires_exact_banner_hero_and_claims_once(self):
  role=105504;b={**sp_events.defaults(role),'id':'test_banner','name':'SP','start':self.now-10,'end':self.now+600,'enabled':True,'version':0,'heroReward':[{'entityId':401,'count':1}]};sp_events.save(self.s,b);name='spEvent_test_banner_heroReward';p=self.s.player(1);self.assertEqual(p['activity']['map'][name]['rewards'][0]['status'],1)
  fixture=Path(__file__).parent/'fixtures/client_profile.cjs';result=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkEvents':True,'checkTeam':True}),text=True,capture_output=True);self.assertEqual(result.returncode,0,result.stderr);self.assertIn(name,[x['name'] for x in json.loads(result.stdout)['eventViews']['sp']['activitys']])
  with self.assertRaises(ValueError):activities.claim_batch(self.s,1,[name],[0])
  p=self.s.player(1);p['team']['roles']['2']=character(role,2);before=stack_count(p,401);self.s.save(p);self.assertEqual(self.s.player(1)['activity']['map'][name]['rewards'][0]['status'],2)
  activities.claim_batch(self.s,1,[name],[0]);self.assertEqual(stack_count(self.s.player(1),401),before+1)
  from server.item_actions import use
  p=self.s.player(1);item=next(item for item in p['bag']['items'].values() if item['kindId']==401);use(p,item,1);self.assertIn('401',p['titleInfoMap']);self.s.save(p)
  with self.assertRaises(ValueError):activities.claim_batch(self.s,1,[name],[0])
