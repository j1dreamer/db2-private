import json,subprocess,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server import activities,liveops
from server.admin import Admin
from server.storage import Store
from server.inventory import insert
from server.state import stack_count

class CrossServerRecruitTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Tester');p['gem']=5000;self.s.save(p);self.admin=Admin(self.s,'x',lambda:[],lambda *a:None)
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def configure(self,name,kind):
  options={'scores':[10,30,50,100,200],'boxes':[[{'entityId':119,'count':1}]]*5,'pool':[{'entityId':kind,'count':1,'weight':4},{'entityId':120,'count':1,'weight':1}]};self.admin.mutate({'action':'activity_config','id':name,'version':0,'enabled':True,'options':options})
 def test_three_distinct_ticket_pools_scores_and_client_data(self):
  mapping=[('scorePoint1',90,353),('scorePoint2',91,332),('scorePoint3',92,39)]
  for name,ticket,prize in mapping:self.configure(name,prize)
  p=self.s.player(1)
  for _,ticket,_ in mapping:insert(p,ticket,11)
  self.s.save(p);before=self.s.player(1)['gem']
  for name,ticket,prize in mapping:
   with self.subTest(name=name),patch('server.gameplay.choose',side_effect=lambda rows:rows[0]):
    r=activities.handle(self.s,1,'logic.playerHandler.scorePoint',{'activityName':name,'times':10});p=self.s.player(1);self.assertEqual(len(r['_temp']['dropList']),10);self.assertTrue(all(x['entityId']==prize for x in r['_temp']['dropList']));self.assertEqual(stack_count(p,ticket),1);self.assertEqual(p['gem'],before);self.assertEqual(p['activity']['scorePointInfoMap'][name]['score'],100);self.assertEqual(p['activity']['scorePointInfoMap'][name]['activityItem']['costMoneyId'],ticket)
    activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':100})
    with self.assertRaises(ValueError):activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':100})
    p=self.s.player(1);self.assertEqual(stack_count(p,ticket),1);state=p['activity']['scorePointInfoMap'][name];self.assertIn(str(prize)+'x1_W4',state['activityItem']['rdDropListDesc']);self.assertTrue(state['receivedScoreMap']['100'])
    with self.assertRaises(ValueError):activities.handle(self.s,1,'logic.playerHandler.scorePoint',{'activityName':name,'times':10,'costGem':0,'isAd':True})
    self.assertEqual(stack_count(self.s.player(1),ticket),1)
  fixture=Path(__file__).parent/'fixtures/client_profile.cjs';result=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':self.s.player(1),'checkEvents':True,'checkTeam':True,'checkRecruitPools':True}),text=True,capture_output=True);self.assertEqual(result.returncode,0,result.stderr);views=json.loads(result.stdout)['eventViews'];data=views['score']['scorePointInfoMap'];self.assertTrue(all(name in data for name,_,_ in mapping));self.assertTrue(all(views['recruitPools'][name]['dropViewItems'][0]['rate']=='80.00' for name,_,_ in mapping))
 def test_ten_thresholds_are_persisted_and_claimed_independently(self):
  name='scorePoint2';scores=[100,300,600,1000,1500,2100,2800,3600,4500,5500]
  boxes=[[{'entityId':119,'count':i+1}] for i in range(10)]
  self.admin.mutate({'action':'activity_config','id':name,'version':0,'enabled':True,'options':{'scores':scores,'boxes':boxes}})
  p=self.s.player(1);p['privateActivities']['weekly']['score'][name]=5500;self.s.save(p)
  info=self.s.player(1)['activity']['scorePointInfoMap'][name]['activityItem']
  self.assertEqual(json.loads(info['needScoresDesc']),scores);self.assertEqual(len(info['boxDropListDescs']),10)
  before=stack_count(self.s.player(1),119)
  activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':5500})
  self.assertEqual(stack_count(self.s.player(1),119),before+10)
  with self.assertRaises(ValueError):activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':5500})
 def test_old_edit_preserves_pool_and_goku_eight_slot_remains_unchanged(self):
  self.configure('scorePoint3',39);body={'action':'activity_config','id':'scorePoint3','version':1,'enabled':True,'options':{'scores':[20,40,60,80,100],'boxes':[[{'entityId':119,'count':1}]]*5}};self.admin.mutate(body);self.assertEqual(liveops.score_pool(self.s,'scorePoint3')[0]['entityId'],39)
  self.assertEqual(activities.DIAL_COST['luck'],113)
 def test_legacy_score_is_converted_once_without_reopening_claimed_boxes(self):
  p=self.s.player(1);weekly=p['privateActivities']['weekly'];weekly.pop('recruitScoreV2',None);weekly['score']['scorePoint1']=13;weekly['boxes']['scorePoint1']={'10':True};self.s.save(p)
  p=self.s.player(1);info=p['activity']['scorePointInfoMap']['scorePoint1'];self.assertEqual(info['score'],130);self.assertTrue(info['receivedScoreMap']['10'])
  self.s.save(p);self.assertEqual(self.s.player(1)['activity']['scorePointInfoMap']['scorePoint1']['score'],130)
