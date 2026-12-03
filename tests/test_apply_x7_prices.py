import copy,tempfile,time,unittest
from pathlib import Path
from server import commerce,offer_reference,offer_shops,sp_events
from server.storage import Store

class ApplyPricesTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'data');self.now=int(time.time())
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_shop_prices_update_in_place_and_protect_shape(self):
  template=offer_reference.presets()[2];body={**template,'id':'OLD_SHOP','version':0,'enabled':True,'limitPeriod':'daily','schedule':{'start':self.now-1,'end':self.now+3600,'repeat':'none','until':0}}
  for r in body['rows']:
   if r['currency']!='free':r['price']=9;r['currency']='gem'
  with self.s.transaction():offer_shops.save(self.s,body)
  self.s.register('buyer','password');p=self.s.create_player(1,'Buyer');p['level']=80;p['gem']=100;self.s.save(p)
  before=copy.deepcopy(offer_shops.config(self.s));shop=before['shops'][0];ids=[r['id'] for r in shop['rows']]
  commerce.handle(self.s,1,'logic.playerHandler.buyGemGoods',{'id':ids[1],'costGem':9})
  self.assertEqual(offer_shops.used(self.s.player(1),shop,shop['rows'][1]),1)
  with self.s.transaction():offer_shops.apply_reference_prices(self.s,{'id':'OLD_SHOP','preset':'x7_recruit','version':1})
  after=offer_shops.config(self.s);new=after['shops'][0]
  self.assertEqual(after['nextId'],before['nextId']);self.assertEqual([r['id'] for r in new['rows']],ids)
  self.assertEqual(offer_shops.used(self.s.player(1),new,new['rows'][1]),1)
  self.assertEqual([r['price'] for r in new['rows']],[0,128,328,648,1000,2000]);self.assertEqual([r['currency'] for r in new['rows']],['free']+['voucher']*5)
  for old,newrow in zip(shop['rows'],new['rows']):
   for key in ('id','limit','enabled','rewards','rotationRewards'):self.assertEqual(old[key],newrow[key])
  self.assertEqual((new['start'],new['end'],new['limitPeriod']),(shop['start'],shop['end'],shop['limitPeriod']))
  with self.assertRaises(ValueError):
   with self.s.transaction():offer_shops.apply_reference_prices(self.s,{'id':'OLD_SHOP','preset':'x7_daily_black','version':2})
  with self.assertRaises(ValueError):
   with self.s.transaction():offer_shops.apply_reference_prices(self.s,{'id':'OLD_SHOP','preset':'x7_recruit','version':1})
  self.assertEqual(offer_shops.config(self.s),after)
 def test_banner_prices_preserve_goods_and_progress(self):
  b={**sp_events.defaults(108004),'id':'EXISTING','start':self.now-1,'end':self.now+3600,'version':0,'enabled':True}
  for row in b['offers']:row['costGem']=9;row['currency']='gem'
  with self.s.transaction():sp_events.save(self.s,b)
  before=copy.deepcopy(sp_events.config(self.s));ids=sp_events.goods_ids(before['banners'][0])
  with self.s.transaction():sp_events.apply_reference_prices(self.s,{'id':'EXISTING','version':1})
  after=sp_events.config(self.s);new=after['banners'][0]
  self.assertEqual(ids,sp_events.goods_ids(new));self.assertEqual([r['costGem'] for r in new['offers']],[128,328,648,1000,2000]);self.assertTrue(all(r['currency']=='voucher' for r in new['offers']))
  for old,row in zip(before['banners'][0]['offers'],new['offers']):self.assertEqual((old['limit'],old['rewards']),(row['limit'],row['rewards']))
  self.assertEqual(before['banners'][0]['pass'],new['pass']);self.assertEqual(before['banners'][0]['pool'],new['pool'])
  with self.assertRaises(ValueError):
   with self.s.transaction():sp_events.apply_reference_prices(self.s,{'id':'EXISTING','version':1})
  self.assertEqual(sp_events.config(self.s),after)
