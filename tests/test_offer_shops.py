import datetime,json,subprocess,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import offer_shops,commerce
from server.admin import Admin
from server.inventory import insert
from server.state import stack_count

class OfferShopsTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.store=Store(Path(self.tmp.name)/'db');self.store.register('tester','password');p=self.store.create_player(1,'Tester');p['gem']=1000;insert(p,2,20);self.store.save(p)
  now=int(time.time());self.body={'id':'test','name':'Shop Bảo Vật','enabled':True,'version':0,'schedule':{'start':now-60,'end':now+3600,'repeat':'none','until':0},'rows':[{'currency':'gem','price':100,'limit':2,'enabled':True,'rewards':[{'entityId':119,'count':2}]},{'currency':'voucher','price':3,'limit':1,'enabled':True,'rewards':[{'entityId':120,'count':1}]}]}
  with self.store.transaction():offer_shops.save(self.store,self.body)
 def tearDown(self):self.store.db.close();self.tmp.cleanup()
 def test_purchase_limits_currency_and_edit(self):
  shop=offer_shops.config(self.store)['shops'][0];one,two=[r['id'] for r in shop['rows']]
  p=self.store.player(1);self.assertEqual(p['activity']['map']['privateOfferShop_test']['resId'],135);self.assertFalse(p['extra']['goodsList'][str(two)]['isNoUsePoint'])
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':two,'costGem':3})
  commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':one,'costGem':100})
  commerce.handle(self.store,1,'logic.playerHandler.costTopUpPoint',{'goodsId':two})
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.costTopUpPoint',{'goodsId':two})
  p=self.store.player(1);self.assertEqual(p['gem'],900);self.assertEqual(stack_count(p,2),17);self.assertEqual(stack_count(p,119),3)
  shop['rows'][0]['price']=200
  with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'schedule':{k:shop[k] for k in ('start','end','repeat','until')}})
  commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':one,'costGem':200})
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':one,'costGem':200})
  self.assertEqual(self.store.player(1)['gem'],700)
 def test_original_activity_panel_renders_offer_shop(self):
  fixture=Path(__file__).parent/'fixtures/client_profile.cjs'
  r=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':self.store.player(1),'checkManagedEvents':True,'checkTeam':True}),text=True,capture_output=True)
  self.assertEqual(r.returncode,0,r.stderr)
  activities=json.loads(r.stdout)['managedEvents']['activitys']
  group=next(a for a in activities if a['name']=='packActivity')
  shop=next(a for a in group['activityItems'] if a['name']=='privateOfferShop_test')
  self.assertEqual(len(shop['rewards']),2)
  self.assertEqual(shop['rewards'][0]['dropList'][0]['entityId'],119)
 def test_stale_version_and_removing_row_rejected(self):
  shop=offer_shops.config(self.store)['shops'][0];body={**shop,'version':0,'schedule':self.body['schedule']}
  with self.assertRaises(ValueError):
   with self.store.transaction():offer_shops.save(self.store,body)
  body['version']=1;body['rows']=body['rows'][:1]
  with self.assertRaises(ValueError):
   with self.store.transaction():offer_shops.save(self.store,body)
 def test_daily_limit_resets_at_vietnam_midnight_for_online_player(self):
  zone=datetime.timezone(datetime.timedelta(hours=7));now=datetime.datetime.now(zone);midnight=(now+datetime.timedelta(days=1)).replace(hour=0,minute=0,second=0,microsecond=0).timestamp()
  shop=offer_shops.config(self.store)['shops'][0]
  shop['rows'][0].update(price=1,limit=5)
  schedule={'start':int(midnight-3600),'end':int(midnight+3600),'repeat':'none','until':0}
  with patch('time.time',return_value=midnight-300):
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'limitPeriod':'daily','schedule':schedule})
   ident=shop['rows'][0]['id'];control=Admin(self.store,'x',lambda:{1},lambda:None)
   for _ in range(5):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   control.tick()
   self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],5)
  with patch('time.time',return_value=midnight+1):
   control.tick();p=self.store.player(1)
   row=p['activity']['map']['privateOfferShop_test']['rewards'][0]
   self.assertEqual((row['buyTimes'],row['buyMaxTimes'],row['status']),(0,5,1))
   fixture=Path(__file__).parent/'fixtures/client_profile.cjs'
   client=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkManagedEvents':True,'checkTeam':True}),text=True,capture_output=True)
   self.assertEqual(client.returncode,0,client.stderr)
   group=next(a for a in json.loads(client.stdout)['managedEvents']['activitys'] if a['name']=='packActivity')
   view=next(a for a in group['activityItems'] if a['name']=='privateOfferShop_test')
   self.assertEqual((view['rewards'][0]['buyTimes'],view['rewards'][0]['buyMaxTimes']),(0,5))
   notices=[json.loads(r['data']) for r in self.store.db.execute("SELECT data FROM notifications WHERE event='onSync'")]
   self.assertTrue(any(n.get('activity',{}).get('map',{}).get('privateOfferShop_test',{}).get('rewards',[{}])[0].get('buyTimes')==0 for n in notices))
   for _ in range(5):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
 def test_change_event_limit_to_daily_preserves_existing_count_until_midnight(self):
  zone=datetime.timezone(datetime.timedelta(hours=7));now=datetime.datetime.now(zone);midnight=(now+datetime.timedelta(days=1)).replace(hour=0,minute=0,second=0,microsecond=0).timestamp()
  shop=offer_shops.config(self.store)['shops'][0];shop['rows'][0].update(price=1,limit=5)
  schedule={'start':int(midnight-3600),'end':int(midnight+3600),'repeat':'none','until':0}
  with patch('time.time',return_value=midnight-300):
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'schedule':schedule})
   ident=shop['rows'][0]['id']
   for _ in range(2):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   shop=offer_shops.config(self.store)['shops'][0]
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':2,'limitPeriod':'daily','schedule':schedule})
   self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],2)
   for _ in range(3):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
  with patch('time.time',return_value=midnight+1):
   self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],0)
   commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
 def test_timed_cycle_resets_and_keeps_count_when_switching_modes(self):
  start=int(time.time())-10;clock=start+5
  schedule={'start':start,'end':start+10800,'repeat':'none','until':0}
  shop=offer_shops.config(self.store)['shops'][0];shop['rows'][0].update(price=1,limit=5)
  with patch('time.time',return_value=clock):
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'limitPeriod':'daily','schedule':schedule})
   ident=shop['rows'][0]['id']
   for _ in range(2):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   shop=offer_shops.config(self.store)['shops'][0]
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':2,'limitPeriod':'event','cycleHours':1,'schedule':schedule})
   p=self.store.player(1);row=p['activity']['map']['privateOfferShop_test']['rewards'][0]
   self.assertEqual(row['buyTimes'],2)
   self.assertEqual(p['activity']['map']['privateOfferShop_test']['end_time'],(start+3600)*1000)
   for _ in range(3):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   control=Admin(self.store,'x',lambda:{1},lambda:None);control.tick()
  with patch('time.time',return_value=start+3601):
   control.tick();p=self.store.player(1);row=p['activity']['map']['privateOfferShop_test']['rewards'][0]
   self.assertEqual((row['buyTimes'],row['status']),(0,1))
   notices=[json.loads(r['data']) for r in self.store.db.execute("SELECT data FROM notifications WHERE event='onSync'")]
   self.assertTrue(any(n.get('activity',{}).get('map',{}).get('privateOfferShop_test',{}).get('rewards',[{}])[0].get('buyTimes')==0 for n in notices))
   commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
   shop=offer_shops.config(self.store)['shops'][0]
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':3,'limitPeriod':'daily','schedule':schedule})
   self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],1)
 def test_existing_event_counts_survive_upgrade_and_period_reconfiguration(self):
  shop=offer_shops.config(self.store)['shops'][0];ident=shop['rows'][0]['id'];p=self.store.player(1)
  p['privateCommerce'].setdefault('offerCounts',{})[shop['id']]={str(ident):2};self.store.save(p)
  self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],2)
  schedule={k:shop[k] for k in ('start','end','repeat','until')}
  with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'cycleHours':1,'schedule':schedule})
  self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],2)
  with self.assertRaises(ValueError):
   with self.store.transaction():offer_shops.save(self.store,{**shop,'version':0,'limitPeriod':'daily','schedule':schedule})
  self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],2)
 def test_daily_manual_reset_does_not_restore_legacy_count(self):
  from server.progress_admin import change
  shop=offer_shops.config(self.store)['shops'][0];ident=shop['rows'][0]['id'];p=self.store.player(1)
  p['privateCommerce'].setdefault('offerCounts',{})[shop['id']]={str(ident):2};self.store.save(p)
  schedule={k:shop[k] for k in ('start','end','repeat','until')}
  with self.store.transaction():offer_shops.save(self.store,{**shop,'version':1,'limitPeriod':'daily','schedule':schedule})
  self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],2)
  with self.store.transaction():change(self.store,{'player':1,'operation':'offer_shop_purchases','eventId':'test'})
  self.assertEqual(self.store.player(1)['activity']['map']['privateOfferShop_test']['rewards'][0]['buyTimes'],0)
