import unittest
from tests.test_bag_actions import BagActionTests
from server import team_actions
from server.profile import character
from server.inventory import entity

class RateCapTest(BagActionTests):
 def test_artifact_and_fruit_never_spend_after_100_percent(self):
  for typ,fragment,kind in [('Artifact',80101,70101),('Fruit',10010,1001)]:
   self.grant(fragment,40);self.call('compose'+typ,{'fragmentId':fragment})
   key=next(k for k,v in self.store.player(1)['bag']['items'].items() if v['kindId']==kind)
   self.call('increase'+typ+'UpgradeStarSuccessRate',{'bagIndex':key})
   self.call('increase'+typ+'UpgradeStarSuccessRate',{'bagIndex':key})
   before=self.store.player(1)
   with self.assertRaisesRegex(ValueError,'100%'):self.call('increase'+typ+'UpgradeStarSuccessRate',{'bagIndex':key})
   after=self.store.player(1)
   self.assertEqual(after['gem'],before['gem']);self.assertEqual(after['bag']['items'][key],before['bag']['items'][key])
 def test_awakening_and_evolution_increase_capped(self):
  p=self.store.player(1);role=character(102201,1,20)
  self.assertGreaterEqual(entity(role['kindId'])['group'],4)
  role['awakeRateIncreaseTimes']=3;role['evolveSkillRateIncreaseTimes']=3
  for action in ('increaseAwakeLevelUpgradeSuccessRate','increaseEvolveSkillSuccessRate'):
   gem=p['gem']
   with self.assertRaises(ValueError):
    if action.startswith('increaseAwake'):team_actions.awake(p,role,action)
    else:team_actions.evolve_skill(p,role,action,{})
   self.assertEqual(p['gem'],gem)
