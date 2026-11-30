import tempfile,time,unittest
from pathlib import Path
from server.storage import Store
from server.admin import Admin
from server import activities,liveops
from server.inventory import insert
from server.state import stack_count
class WheelToggleTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');self.s.create_player(1,'Tester');self.admin=Admin(self.s,'x',lambda:[],lambda *a:None)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_all_five_have_independent_switches_and_no_charges_when_closed(self):
  p=self.s.player(1)
  for ticket in activities.DIAL_COST.values():insert(p,ticket,1)
  self.s.save(p)
  for kind,ticket in activities.DIAL_COST.items():
   with self.subTest(kind=kind):
    before=self.s.player(1);self.admin.mutate({'action':'wheel_toggle','type':kind,'enabled':False,'version':0});self.assertFalse(liveops.is_open(self.s,'dial:'+kind))
    with self.assertRaises(ValueError):activities.handle(self.s,1,'logic.playerHandler.rollDial',{'type':kind,'times':1})
    self.assertEqual(stack_count(self.s.player(1),ticket),stack_count(before,ticket));self.assertEqual(self.s.player(1)['gem'],before['gem'])
    self.admin.mutate({'action':'wheel_toggle','type':kind,'enabled':True,'version':1});self.assertTrue(liveops.is_open(self.s,'dial:'+kind))
    activities.handle(self.s,1,'logic.playerHandler.rollDial',{'type':kind,'times':1})
 def test_toggle_keeps_schedule_and_optimistic_version(self):
  now=int(time.time());self.admin.mutate({'action':'activity_config','id':'dial:luck','version':0,'enabled':True,'description':'Custom','schedule':{'start':now-10,'end':now+500}})
  self.admin.mutate({'action':'wheel_toggle','type':'luck','enabled':False,'version':1});cfg=liveops.configured(self.s,'dial:luck');self.assertEqual(cfg['description'],'Custom');self.assertEqual(cfg['start'],now-10);self.assertFalse(cfg['enabled'])
  with self.assertRaisesRegex(ValueError,'cửa sổ khác'):self.admin.mutate({'action':'wheel_toggle','type':'luck','enabled':True,'version':1})
