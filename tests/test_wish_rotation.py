import tempfile,time,unittest,json
from pathlib import Path
from unittest.mock import patch
from server import liveops,summon_wish,wish_rotation
from server.storage import Store
from server.admin import Admin,stamp
from server.gameplay import draw
from server.inventory import insert

class WishRotationTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Hero');insert(p,120,3);self.s.save(p);self.admin=Admin(self.s,'x',lambda:[],lambda:None)
  self.a,self.b,self.c,self.fixed=list(summon_wish.role_map())[:4];self.map=summon_wish.role_map();liveops.put(self.s,summon_wish.KEY,summon_wish.validate({'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'classes':[self.a,self.fixed]}))
  self.start=int(time.time())-1;self.body={'action':'wish_rotation_save','version':0,'enabled':True,'start':self.start,'end':self.start+180,'step':60,'heroes':[self.map[self.b],self.map[self.c]]};self.admin.mutate(self.body)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_effective_classes_and_progress_persists_at_change(self):
  with patch('time.time',return_value=self.start+1):
   p=self.s.player(1);self.assertEqual(p['point']['advancedSpecialInfo']['classIds'],[self.b,self.fixed]);p['point']['advancedLuck']=79;self.s.save(p);old=stamp(self.s)
  with patch('time.time',return_value=self.start+61):
   self.assertNotEqual(stamp(self.s),old);p=self.s.player(1);self.assertEqual(p['point']['advancedSpecialInfo']['classIds'],[self.c,self.fixed]);self.assertEqual(p['point']['advancedLuck'],79)
   reward=draw(self.s,1,'advanced',1);self.assertEqual(reward['_temp']['dropList'][0]['entityId'],self.map[self.c])
  with patch('time.time',return_value=self.start+181):self.assertEqual(self.s.player(1)['point']['advancedSpecialInfo']['classIds'],[self.a,self.fixed])
 def test_collision_and_removal_are_rejected(self):
  with self.assertRaises(ValueError):self.admin.mutate({**self.body,'version':1,'heroes':[self.map[self.fixed]]})
  with self.assertRaises(ValueError):self.admin.mutate({'action':'summon_wish_save','version':1,'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'heroes':[self.map[self.a],self.map[self.b]]})
