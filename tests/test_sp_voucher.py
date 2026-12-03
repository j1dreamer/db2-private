import tempfile,time,unittest
from pathlib import Path
from server.storage import Store
from server import activities,commerce,sp_events
from server.inventory import insert
from server.state import stack_count
class SPVoucherTests(unittest.TestCase):
 def test_voucher_purchase_progress_and_limit(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;insert(p,1,400);s.save(p)
   now=int(time.time());b={**sp_events.defaults(107804),'id':'test','start':now-5,'end':now+3600,'version':0,'enabled':True};sp_events.save(s,b)
   p=s.player(1);goods=sp_events.goods_ids(b);offer=p['extra']['goodsList'][str(goods)];self.assertEqual(offer['needPoint'],128);self.assertFalse(offer['isNoUsePoint']);before=stack_count(p,20);v=stack_count(p,1)
   with self.assertRaises(ValueError):commerce.handle(s,1,'logic.playerHandler.buyGemGoods',{'id':goods,'costGem':300})
   commerce.handle(s,1,'logic.playerHandler.costTopUpPoint2',{'goodsId':goods});p=s.player(1);self.assertEqual(stack_count(p,1),v-128);self.assertEqual(stack_count(p,20),before+2);self.assertEqual(sp_events.state(p,b)['credit'],128)
   with self.assertRaises(ValueError):commerce.handle(s,1,'logic.playerHandler.costTopUpPoint2',{'goodsId':goods})
   s.db.close()
 def test_unlock_pass_using_voucher(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;insert(p,2,1000);s.save(p)
   now=int(time.time());b={**sp_events.defaults(107804),'id':'unlock','start':now-5,'end':now+3600,'version':0,'enabled':True};sp_events.save(s,b)
   p=s.player(1);goods=sp_events.goods_ids(b)+len(b['offers'])+1;self.assertEqual(p['extra']['goodsList'][str(goods)]['needPoint'],600);before=stack_count(p,2)
   commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':goods});p=s.player(1)
   self.assertEqual(stack_count(p,2),before-600);self.assertTrue(sp_events.state(p,b)['passUnlocked']);self.assertEqual(sp_events.state(p,b)['credit'],600)
   with self.assertRaises(ValueError):commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':goods})
   s.db.close()
