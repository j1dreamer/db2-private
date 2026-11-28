import copy,json,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import activities,liveops,commerce,economy
from server.inventory import insert
from server.state import stack_count
from server.admin import Admin
class ReferenceEventsTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');self.s.create_player(1,'Tester');self.admin=Admin(self.s,'test',lambda:set(),lambda:None)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_separate_wheels_match_display_charge_correct_ticket_and_keep_global_fallback(self):
  legacy=[{'entityId':119,'count':i+1,'weight':1}for i in range(8)];self.admin.mutate({'action':'wheel_prizes','entries':legacy})
  vip=[{'entityId':120,'count':i+11,'weight':1}for i in range(8)];self.admin.mutate({'action':'wheel_prizes','type':'vip','entries':vip,'version':0})
  p=self.s.player(1);insert(p,113,2);insert(p,114,2);self.s.save(p)
  self.assertTrue(all(k==119 for k,n,w in liveops.prizes(self.s,'luck')));self.assertTrue(all(k==120 for k,n,w in liveops.prizes(self.s,'vip')))
  with patch('server.activities.pick',return_value=0):
   a=activities.handle(self.s,1,'logic.playerHandler.rollDial',{'type':'luck','times':1});b=activities.handle(self.s,1,'logic.playerHandler.rollDial',{'type':'vip','times':1})
  self.assertEqual(a['_temp']['entityCountMap'],{'119':1});self.assertEqual(b['_temp']['entityCountMap'],{'120':11});p=self.s.player(1);self.assertEqual(stack_count(p,113),1);self.assertEqual(stack_count(p,114),1);self.assertIn('120x11_',p['activity']['dial']['vipDesc']);self.assertIn('119x1_',p['activity']['dial']['luckDesc'])
  with self.assertRaises(ValueError):self.admin.mutate({'action':'wheel_prizes','type':'vip','entries':vip,'version':0})
 def test_individual_board_tiles_and_lap_preview_are_used_for_real_awards(self):
  base={'tiles':[[{'entityId':101,'count':5}]]*4,'lap':[{'entityId':93,'count':100}],'board':{'1':[{'entityId':102,'count':321}],'4':[{'entityId':119,'count':2}],'7':'event'}}
  cfg=liveops.validate_activity('dream',{'options':base});liveops.put(self.s,'activity:dream',cfg)
  p=self.s.player(1);insert(p,95,3);self.s.save(p);p=self.s.player(1);self.assertEqual(len(p['activity']['dream']['activityItem']['rewardMap']),58);self.assertEqual(p['activity']['dream']['activityItem']['rewardMap']['4'],'119x2')
  result=activities.handle(self.s,1,'logic.playerHandler.dreamRoll',{'diyPoint':1});self.assertEqual(result['_temp']['entityCountMap'],{'102':321})
  result=activities.handle(self.s,1,'logic.playerHandler.dreamRoll',{'diyPoint':3});self.assertEqual(result['_temp']['entityCountMap'],{'119':2})
  for board in ({'59':'event'},{'0':'event'},{'2':[]},{'3':'client-says-win'}):
   with self.assertRaises(ValueError):liveops.validate_activity('dream',{'options':{**base,'board':board}})
 def test_ruins_exchange_stays_closed_until_enabled_and_event_limits_survive_midnight(self):
  from server.event_references import catalog
  rows=catalog()['ruinsShop']['rows'];self.assertEqual([(r['price'],r['maxBuyTimes'])for r in rows],[(888,1),(200,10),(888,1),(150,5),(666,3),(100,20)])
  p=self.s.player(1);insert(p,93,10000);self.s.save(p)
  with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':6})
  now=int(time.time());body={'section':'exchanges','name':'privateRuins','moneyId':93,'enabled':True,'limitPeriod':'event','schedule':{'start':now-60,'end':now+4*86400},'rows':[{**r,'id':i,'rewards':[{'entityId':r['entityId'],'count':r['count']}]}for i,r in enumerate(rows,1)]};economy.save(self.s,body)
  result=commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':1});self.assertEqual(result['_temp']['entityCountMap'],{'604':1})
  with patch('time.time',return_value=now+86400):
   with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':1})
   self.assertEqual(self.s.player(1)['activity']['exchangeMap']['2']['list'][0]['buyTimes'],1)
  result=commerce.handle(self.s,1,'logic.playerHandler.exchange',{'exchangeId':2,'id':6});self.assertEqual(result['_temp']['entityCountMap'],{'60007':2000})
 def test_reference_catalog_has_no_fabricated_rates(self):
  from server.event_references import catalog
  c=catalog();self.assertFalse(c['ratesVerified']);self.assertEqual(len(c['wheels']),3);self.assertTrue(all(len(w['entries'])==8 and w['rates']is None for w in c['wheels']));self.assertGreater(len(c['dream']['unmappedSlots']),0)
