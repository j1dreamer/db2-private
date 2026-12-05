import json,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import liveops,summon_wish,gacha_rotation
from server.gameplay import rows

class WishRefreshTest(unittest.TestCase):
 def test_rates_match_and_pool_edits_apply_immediately(self):
  with tempfile.TemporaryDirectory() as tmp:
   s=Store(Path(tmp)/'game.db');self.addCleanup(s.db.close)
   s.register('tester','password');s.create_player(1,'Hero')
   classes=sorted(gacha_rotation.sss_classes())[:10]
   liveops.put(s,summon_wish.KEY,{'enabled':True,'maxLuck':80,'baseBps':100,'maxBps':200,'classes':classes})
   p=s.player(1)
   with patch('server.gacha_rotation.entries',wraps=gacha_rotation.entries) as calls:
    summon_wish.refresh(s,p)
    self.assertEqual(calls.call_count,2) # effective list and one shared odds snapshot
   info=p['point']['advancedSpecialInfo'];bonus=summon_wish.chance_bps(summon_wish.config(s),p['point']['advancedLuck'])/10000
   for cls in info['classIds']:
    expected=(bonus+(1-bonus)*float(summon_wish.native_probability(s,p,cls)))/2
    self.assertAlmostEqual(info['baseRateMap'][str(cls)],expected)
   kind=summon_wish.role_map()[classes[0]]
   row={'entityId':kind,'weight':1,'count':1,'extra':{'star':3}}
   s.db.execute('INSERT OR REPLACE INTO pool_entries VALUES(?,?,?)',(202,kind,json.dumps(row)))
   summon_wish.refresh(s,p)
   self.assertEqual(p['point']['advancedSpecialInfo']['baseRateMap'][str(classes[0])],.5)
