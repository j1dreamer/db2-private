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
  p=self.store.player(1);bag=p['bag'];limits=info(p);self.assertEqual(limits['endlessMax'],5000);self.assertEqual(limits['expeditionMax'],13);self.assertEqual(limits['sixExpeditionMax'],12)
  with self.assertRaises(ValueError):self.call('endless_floor',value=5001)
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
 def test_adventure_progress_sets_and_retreats_without_grants(self):
  from server.progress_admin import ordered_stages
  p=self.store.player(1);bag=p['bag'];self.call('adventure_progress',mapType=1,value=2);p=self.store.player(1);stages=ordered_stages(1)
  from server import adventure
  self.assertEqual([adventure.stars(p,adventure.map_info(s['kindId'])[0],s['kindId']) for s in stages[:3]],[1,1,0]);self.assertEqual(p['bag'],bag)
  self.call('adventure_progress',mapType=1,value=1);p=self.store.player(1);self.assertEqual(adventure.stars(p,adventure.map_info(stages[1]['kindId'])[0],stages[1]['kindId']),0)
  with self.assertRaises(ValueError):self.call('adventure_progress',mapType=1,value=len(stages)+1)
 def test_reset_named_shop_counters_and_recruit_without_other_counters(self):
  p=self.store.player(1);p['privateCommerce']['counts'].update({'goods:1':1,'goods:2':2,'exchange:1':5});p['privateActivities']['weekly']['boxes']['scorePoint1']={'10':True};p['privateActivities']['weekly']['score']['scorePoint1']=30;self.store.save(p)
  self.call('goods_purchases',value=1);self.call('exchange_purchases',eventId='exchange');self.call('recruit_boxes',eventId='scorePoint1')
  p=self.store.player(1);self.assertNotIn('goods:1',p['privateCommerce']['counts']);self.assertEqual(p['privateCommerce']['counts']['goods:2'],2);self.assertNotIn('exchange:1',p['privateCommerce']['counts']);self.assertEqual(p['privateActivities']['weekly']['score']['scorePoint1'],30);self.assertNotIn('scorePoint1',p['privateActivities']['weekly']['boxes'])
  with self.assertRaises(ValueError):self.call('exchange_purchases',eventId='not-a-shop')
 def test_shop_refresh_and_offer_limits(self):
  from server import offer_shops
  now=int(time.time());body={'id':'sale','name':'Shop thử','enabled':True,'version':0,'schedule':{'start':now-60,'end':now+3600,'repeat':'none','until':0},'rows':[{'currency':'gem','price':100,'limit':2,'enabled':True,'rewards':[{'entityId':119,'count':2}]}]}
  with self.store.transaction():offer_shops.save(self.store,body)
  p=self.store.player(1);p['privateCommerce'].setdefault('offerCounts',{})['sale']={'1500000000':2};p['shop']['refreshTimesMap']['1']=3;self.store.save(p)
  self.call('offer_shop_purchases',eventId='sale');self.call('standard_shop_refresh',value=1);p=self.store.player(1)
  self.assertNotIn('sale',p['privateCommerce']['offerCounts']);self.assertEqual(p['shop']['refreshTimesMap']['1'],0)
  with self.assertRaises(ValueError):self.call('standard_shop_refresh',value=15)
 def test_reset_banner_claims_and_daily_offers_only(self):
  from server import sp_events
  now=int(time.time());body={**sp_events.defaults(),'id':'sp_test','name':'SP Test','enabled':True,'version':0,'start':now-10,'end':now+3600}
  with self.store.transaction():sp_events.save(self.store,body)
  p=self.store.player(1);s=sp_events.state(p,sp_events.config(self.store)['banners'][0]);s['times']=17;s['claims']={'spEvent_sp_test_login':[0]};s['offers']={p['privateDay']+':0':1,'2001-01-01:0':4};self.store.save(p)
  self.call('banner_claims',eventId='sp_test');self.call('banner_offers_daily',eventId='sp_test');p=self.store.player(1);s=p['privateActivities']['spCampaigns']['sp_test']
  self.assertEqual(s['claims'],{});self.assertEqual(s['times'],17);self.assertEqual(s['offers'],{'2001-01-01:0':4})
 def test_dream_recruit_and_chapter_reset(self):
  p=self.store.player(1);p['privateActivities']['weekly']['dream']={'curPos':40,'logs':[]};p['privateActivities']['weekly']['dreamTimes']=12;p['privateActivities']['weekly']['score']['scorePoint1']=30;p['privateActivities']['weekly']['boxes']['scorePoint1']={'10':True};p['bmapBoxReceivedMap']['101']={'14':True};self.store.save(p)
  self.call('dream_progress');self.call('recruit_progress',eventId='scorePoint1');self.call('chapter_boxes',value=101)
  p=self.store.player(1);self.assertEqual(p['privateActivities']['weekly']['dream']['curPos'],0);self.assertEqual(p['privateActivities']['weekly']['dreamTimes'],0);self.assertNotIn('scorePoint1',p['privateActivities']['weekly']['score']);self.assertNotIn('101',p['bmapBoxReceivedMap'])
 def test_reset_banner_daily_limit_preserves_rank(self):
  from server import sp_events
  now=int(time.time());body={**sp_events.defaults(),'id':'sp_limit','name':'SP Test','enabled':True,'version':0,'start':now-10,'end':now+3600}
  with self.store.transaction():sp_events.save(self.store,body)
  p=self.store.player(1);s=sp_events.state(p,sp_events.config(self.store)['banners'][0]);s.update(luck=8,gemTimes=5,times=30);self.store.save(p)
  self.call('banner_roll_limits',eventId='sp_limit');s=self.store.player(1)['privateActivities']['spCampaigns']['sp_limit']
  self.assertEqual((s['luck'],s['gemTimes'],s['times']),(0,0,30))
