import unittest
from server.gameplay import pool_role_ids,rows

class GachaRolePreviewTest(unittest.TestCase):
 def test_default_pools_follow_all_drop_references_and_first_draw(self):
  roles={r['kindId'] for r in rows('role')}
  for pool,first in ((102,100801),(202,101101),(203,101101),(204,101101)):
   ids=pool_role_ids(pool,[])
   self.assertIn(first,ids)
   self.assertEqual(len(ids),len(set(ids)))
   self.assertTrue(set(ids)<=roles)
   self.assertGreater(len(ids),4)
 def test_custom_pool_only_shows_its_heroes(self):
  hero=next(r['kindId'] for r in rows('role'))
  self.assertEqual(pool_role_ids(202,[{'entityId':hero,'weight':1},{'entityId':119,'weight':20}]),[hero])
