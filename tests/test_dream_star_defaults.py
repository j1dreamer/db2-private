import datetime,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import activities,liveops,dream_rotation
from server.inventory import insert,entity
from server.item_actions import description
from server.state import stack_count

class DreamStarDefaultsTests(unittest.TestCase):
 def test_board_and_stars_default(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Hero');insert(p,61003,10);s.save(p)
   p=s.player(1);board=p['activity']['dream']['activityItem']['rewardMap'];self.assertEqual(len(board),58);self.assertEqual(sum(x=='event' for x in board.values()),5)
   kinds=[entity(description(x)[0]['entityId'])['type'] for x in board.values() if x!='event'];self.assertEqual(set(kinds),{'soul','artifactFragment','money','box','consumables'})
   info=p['activity']['scorePointInfoMap']['scorePointStarSign']['activityItem'];self.assertEqual(info['costMoneyId'],61003);self.assertTrue(all(entity(r['entityId'])['type'] in ('money','starSign') for r in liveops.score_pool(s,'scorePointStarSign')))
   activities.handle(s,1,'logic.playerHandler.scorePoint',{'activityName':'scorePointStarSign','times':10})
   p=s.player(1);before=stack_count(p,61003);activities.handle(s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':'scorePointStarSign','score':10});self.assertEqual(stack_count(s.player(1),61003),before+5)
   s.db.close()
 def test_multiple_reward_categories_match_visible_landing(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');s.create_player(1,'Hero');p=s.player(1);insert(p,95,5)
   board=p['activity']['dream']['activityItem']['rewardMap']
   for pos in (1,2,3,6,8):
    p['privateActivities']['weekly']['dream']['curPos']=pos-1
    awarded,temp=activities.dream_roll(p,{'diyPoint':1})
    self.assertEqual(awarded,description(board[str(pos)]));self.assertEqual(temp['authoritativePos'],pos)
   s.db.close()
 def test_legacy_default_dream_options_migrate_and_keep_lap(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');s.create_player(1,'Hero')
   liveops.put(s,'activity:dream',{'enabled':True,'options':{'tiles':[description(x) for x in ('101x5000','20001x5','93x10','23001x5')],'lap':description('93x500')}})
   board=s.player(1)['activity']['dream']['activityItem'];self.assertEqual(board['fillReward'],'93x500');self.assertEqual(entity(description(board['rewardMap']['1'])[0]['entityId'])['type'],'artifactFragment');s.db.close()
