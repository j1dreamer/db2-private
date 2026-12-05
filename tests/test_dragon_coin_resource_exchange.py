import datetime,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server import commerce,economy,liveops
from server.inventory import insert
from server.state import stack_count
from server.storage import Store
class DragonCoinResourceExchangeTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Hero');insert(p,121,1000);self.s.save(p)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_old_saved_catalog_gets_offers_once(self):
  liveops.put(self.s,'economy:exchanges',{'privateTicketExchange':{'enabled':True,'list':[{'id':90001,'getDesc':'119x10','needDesc':'121x10','maxBuyTimes':100}]}})
  a=economy.exchanges(self.s)['privateTicketExchange']['list'];b=economy.exchanges(self.s)['privateTicketExchange']['list'];self.assertEqual(a,b);self.assertEqual(len(a),10)
  rows={x['id']:x for x in self.s.player(1)['activity']['exchange2']['list']};self.assertEqual(rows[90093]['needDesc'],'121x60');self.assertEqual(rows[90093]['getDesc'],'85x1');self.assertEqual(rows[90094]['getDesc'],'60007x200')
 def test_purchase_and_weekly_reset(self):
  monday=datetime.datetime(2026,12,7,0,tzinfo=datetime.timezone(datetime.timedelta(hours=7))).timestamp()
  with patch('time.time',return_value=monday):
   p=self.s.player(1);coins=stack_count(p,121);stone=stack_count(p,85)
   for _ in range(5):commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90093})
   with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90093})
   p=self.s.player(1);self.assertEqual(stack_count(p,121),coins-300);self.assertEqual(stack_count(p,85),stone+5)
   self.assertEqual(next(x for x in p['activity']['exchange2']['list'] if x['id']==90093)['buyTimes'],5)
  with patch('time.time',return_value=monday+604800):
   p=self.s.player(1);self.assertEqual(next(x for x in p['activity']['exchange2']['list'] if x['id']==90093)['buyTimes'],0);commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90093})
 def test_treasure_and_sp_box_are_exact_and_openable(self):
  from server.item_actions import handle
  p=self.s.player(1);before=stack_count(p,121)
  result=commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90098})
  self.assertEqual(result['_temp']['entityCountMap'],{'351_id_90000010':1})
  p=self.s.player(1);self.assertEqual(stack_count(p,121),before-20)
  box=next(v for v in p['bag']['items'].values() if v.get('kindName')=='Rương chọn SP · 10 mảnh')
  fragment=stack_count(p,50550)
  handle(self.s,1,'logic.playerHandler.selectBoxReward',{'bagIndex':box['idx'],'itemCount':1,'rewardIdxs':[0],'clientContentRevision':16})
  self.assertEqual(stack_count(self.s.player(1),50550),fragment+10)
  commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90097});p=self.s.player(1);self.assertEqual(stack_count(p,731),1);self.assertEqual(stack_count(p,121),before-60)
 def test_insufficient_funds_is_atomic(self):
  p=self.s.player(1)
  for item in p['bag']['items'].values():
   if item['kindId']==121:item['count']=0
  self.s.save(p)
  with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange2Buy',{'id':90093})
