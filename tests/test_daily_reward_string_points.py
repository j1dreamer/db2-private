import tempfile,unittest
from pathlib import Path
from server.storage import Store
from server.tasks import handle
from server.state import stack_count
class DailyRewardPointTests(unittest.TestCase):
 def test_native_string_milestones_are_granted_once(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');p['task']['dailyActivePoint']=45;p['task']['weeklyActivePoint']=500;s.save(p)
   before=stack_count(s.player(1),121);r=handle(s,1,'logic.playerHandler.receiveTaskActiveAward',{'type':'daily','point':'30'});self.assertEqual(r['_temp']['entityCountMap']['121'],30);self.assertEqual(stack_count(s.player(1),121),before+30)
   with self.assertRaises(ValueError):handle(s,1,'logic.playerHandler.receiveTaskActiveAward',{'type':'daily','point':'30'})
   r=handle(s,1,'logic.playerHandler.receiveTaskActiveAward',{'type':'weekly','point':'500'});self.assertEqual(r['_temp']['entityCountMap']['102'],300)
   for value in ('030',' 30','-1','9999999',True,None):
    with self.assertRaises(ValueError):handle(s,1,'logic.playerHandler.receiveTaskActiveAward',{'type':'daily','point':value})
   s.db.close()
