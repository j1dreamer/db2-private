import json,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server.admin import Admin,stamp
from server.gameplay import draw,rows
from server.inventory import insert
from server import gacha_rotation,summon_wish

class GachaRotationTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('user','password');p=self.s.create_player(1,'Goku');insert(p,120,20);self.s.save(p)
  self.admin=Admin(self.s,'x',lambda:[],lambda:None);self.roles=[r['kindId'] for r in rows('role') if r['kindId'] in summon_wish.role_map().values()][:4];self.a,self.b,self.c,self.d=self.roles
  for ident,weight in ((self.a,7),(self.d,3)):
   self.admin.mutate({'action':'gacha_entry','pool':202,'entity':ident,'weight':weight,'count':1,'star':3})
  self.start=int(time.time())-2;self.body={'action':'gacha_rotation_save','pool':202,'enabled':True,'slot':self.a,'start':self.start,'end':self.start+300,'step':60,'candidates':[{'entityId':self.b,'count':1,'extra':{'star':3}},{'entityId':self.c,'count':1,'extra':{'star':3}}],'version':0}
  self.admin.mutate(self.body)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_schedule_preserves_weight_and_restores_original(self):
  for offset,expected in ((0,self.b),(59,self.b),(60,self.c),(120,self.b),(300,self.a)):
   result=gacha_rotation.entries(self.s,202,self.start+offset);self.assertEqual([(r['entityId'],r['weight']) for r in result],[(expected,7),(self.d,3)])
  self.assertEqual(gacha_rotation.base_entries(self.s,202)[0]['entityId'],self.a)
 def test_roll_preview_and_probability_follow_same_active_slot(self):
  with patch('time.time',return_value=self.start+60):
   with patch('server.gameplay.choose',side_effect=lambda choices:choices[0]):result=draw(self.s,1,'advanced',1)
   self.assertEqual(result['_temp']['dropList'][0]['entityId'],self.c)
   p=self.s.player(1);self.assertIn(self.c,p['extra']['privateGachaPools']['202']);self.assertNotIn(self.b,p['extra']['privateGachaPools']['202'])
   class_id=next(r['classId'] for r in rows('role') if r['kindId']==self.c)
   self.assertAlmostEqual(float(summon_wish.native_probability(self.s,p,class_id)),0.7)
   dto=self.admin.gacha()['pools'][1];self.assertIn(self.c,[r['id'] for r in dto['heroes']]);self.assertEqual(dto['rotation']['current']['entityId'],self.c)
 def test_changes_push_stamp_and_protect_active_slot(self):
  with patch('time.time',return_value=self.start+1):a=stamp(self.s)
  with patch('time.time',return_value=self.start+61):b=stamp(self.s)
  self.assertNotEqual(a,b)
  with self.assertRaises(ValueError):self.admin.mutate({'action':'gacha_remove','pool':202,'entity':self.a})
  with self.assertRaises(ValueError):self.admin.mutate({'action':'gacha_entry','pool':202,'entity':self.b,'weight':1,'count':1,'star':3})
 def test_online_sync_on_rotation_and_expiration(self):
  p=self.s.player(1);self.admin.online_ids=lambda:[p['id']]
  with patch('time.time',return_value=self.start+1):
   with self.s.transaction():self.admin.sync(self.admin.snapshots())
  with patch('time.time',return_value=self.start+61):
   self.admin.tick();p=self.s.player(1);self.assertIn(self.c,p['extra']['privateGachaPools']['202'])
  row=self.s.db.execute("SELECT data FROM notifications WHERE event='onSync' ORDER BY id DESC LIMIT 1").fetchone();payload=json.loads(row[0]);self.assertIn(self.c,payload['extra']['privateGachaPools']['202']);self.assertEqual(payload['extra']['privateGachaRotation']['202']['nextAt'],self.start+120)
  with patch('time.time',return_value=self.start+301):self.admin.tick()
  row=self.s.db.execute("SELECT data FROM notifications WHERE event='onSync' ORDER BY id DESC LIMIT 1").fetchone();payload=json.loads(row[0]);self.assertIn(self.a,payload['extra']['privateGachaPools']['202']);self.assertFalse(payload['extra']['privateGachaRotation']['202']['active'])
 def test_one_candidate_counts_down_to_end(self):
  self.admin.mutate({**self.body,'version':1,'candidates':self.body['candidates'][:1]})
  self.assertEqual(gacha_rotation.state(self.s,202,self.start+61)['nextAt'],self.start+300)
 def test_rejects_invalid_collision_and_stale_config(self):
  with self.assertRaises(ValueError):self.admin.mutate({**self.body,'version':1,'candidates':[{'entityId':self.d,'count':1,'extra':{'star':3}}]})
  with self.assertRaises(ValueError):self.admin.mutate(self.body)
