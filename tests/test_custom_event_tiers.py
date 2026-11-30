import tempfile,time,unittest,sqlite3
from pathlib import Path
from server.storage import Store
from server.admin import Admin
from server import activities
from server.state import consume,stack_count
class CustomTiersTest(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.store=Store(Path(self.tmp.name)/'db');self.store.register('tester','password');p=self.store.create_player(1,'Tester');p['gem']=1000;self.store.save(p);self.admin=Admin(self.store,'x',lambda:[],lambda *a:None)
 def tearDown(self):self.store.db.close();self.tmp.cleanup()
 def test_three_independent_tiers_and_claim_history(self):
  now=int(time.time());b={'action':'event_save','id':'TEST_TIERS','name':'Tiers','start':now-20,'end':now+3600,'enabled':True,'requirement':{'metric':'gem_spent','target':3},'rewards':[{'entityId':119,'count':1}],'extraTiers':[{'target':5,'rewards':[{'entityId':119,'count':2}]},{'target':10,'rewards':[{'entityId':119,'count':3}]}]}
  self.admin.mutate(b);p=self.store.player(1);consume(p,102,5);self.store.save(p);p=self.store.player(1);activities.refresh(self.store,p);self.store.save(p);self.assertEqual([r['status'] for r in p['activity']['map']['TEST_TIERS']['rewards']],[2,2,1]);base=stack_count(p,119)
  activities.claim_batch(self.store,1,['TEST_TIERS','TEST_TIERS'],[0,1]);self.assertEqual(stack_count(self.store.player(1),119),base+3)
  with self.assertRaises(sqlite3.IntegrityError):activities.claim_batch(self.store,1,['TEST_TIERS'],[1])
  with self.assertRaises(ValueError):activities.claim_batch(self.store,1,['TEST_TIERS'],[2])
  b.update(version=1,extraTiers=[])
  with self.assertRaisesRegex(ValueError,'đã có người nhận'):self.admin.mutate(b)
  b['extraTiers']=[{'target':5,'rewards':[{'entityId':119,'count':2}]}];self.admin.mutate(b)
 def test_banner_exchange_is_scoped_and_charges_currency(self):
  from server import sp_events,commerce
  from server.inventory import insert
  now=int(time.time());b={**sp_events.defaults(),'id':'banner','name':'SP','start':now-10,'end':now+600,'enabled':True,'version':0,'exchange':{'enabled':True,'moneyId':116,'rows':[{'id':1,'price':2,'maxBuyTimes':1,'rewards':[{'entityId':119,'count':3}]}]}}
  sp_events.save(self.store,b);p=self.store.player(1);insert(p,116,5);before=stack_count(p,119);self.store.save(p)
  commerce.handle(self.store,1,'logic.playerHandler.spWishExchangeBuy',{'id':1});p=self.store.player(1);self.assertEqual(stack_count(p,116),3);self.assertEqual(stack_count(p,119),before+3)
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.spWishExchangeBuy',{'id':1})
  b.update(version=1,start=now-9);sp_events.save(self.store,b)
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.spWishExchangeBuy',{'id':1})
 def test_old_edit_preserves_extra_tiers(self):
  now=int(time.time());b={'action':'event_save','id':'TEST','name':'T','start':now-1,'end':now+600,'rewards':[{'entityId':119,'count':1}],'extraTiers':[{'target':0,'rewards':[{'entityId':120,'count':1}]}]};self.admin.mutate(b);b.pop('extraTiers');b['version']=1;self.admin.mutate(b);self.assertEqual(len(self.admin.event_view(__import__('json').loads(self.store.db.execute('SELECT data FROM events WHERE id=?',('TEST',)).fetchone()[0]))['extraTiers']),1)
