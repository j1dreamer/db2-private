import json,subprocess,tempfile,time,unittest
from pathlib import Path
from server.storage import Store
from server import offer_shops,commerce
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
