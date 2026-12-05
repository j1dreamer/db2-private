import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import adventure,economy,liveops
from server.state import stack_count
class StageRewardFix(unittest.TestCase):
 def test_stage_item_count_is_three_regardless_of_original_value(self):
  _,s=adventure.map_info(13002)
  with patch('server.adventure.secrets.choice',return_value=125):r=adventure.reward_plan(s)
  self.assertEqual(next(x['count'] for x in r if x['entityId']==40115),3)
  _,elite=adventure.map_info(23001)
  with patch('server.adventure.secrets.randbelow',side_effect=[0,1,2]),patch('server.adventure.secrets.choice',return_value=145):r=adventure.reward_plan(elite)
  self.assertEqual(next(x['count'] for x in r if x['entityId']==50170),3)
 def test_chapter_chests_limited_vouchers_and_preview_match(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');p['smapStarMap']['1']['130']={str(13000+i):3 for i in range(2,15,2)};s.save(p)
   for threshold,wanted in ((14,10000),(21,20000)):
    before=stack_count(s.player(1),1);response=adventure.receive_box(s,1,{'bmapId':130,'star':threshold});self.assertEqual(stack_count(s.player(1),1)-before,wanted);self.assertEqual(response['_temp']['entityCountMap']['1'],wanted)
    box=economy.runtime_config(s)['chapterBoxes']['130']['box2' if threshold==14 else 'box3'];self.assertIn('1x'+str(wanted),box)
   with self.assertRaises(ValueError):adventure.receive_box(s,1,{'bmapId':130,'star':21})
   s.db.close()
 def test_old_config_migrates_and_nonvoucher_extras_survive(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');liveops.put(s,'economy:rewards',{'stars14':[{'entityId':2,'count':1,'extra':{}},{'entityId':102,'count':50,'extra':{}}],'stars21':[{'entityId':2,'count':2,'extra':{}}],'expedition':[],'sixExpedition':[],'voucherExpiryMinute':1439});r=economy.reward_settings(s)
   self.assertEqual(r['stars14'],[{'entityId':102,'count':50,'extra':{}},{'entityId':1,'count':10000,'extra':{}}]);self.assertEqual(r['stars21'][0]['count'],20000);s.db.close()
