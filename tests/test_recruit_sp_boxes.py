import json,subprocess,tempfile,unittest
from pathlib import Path
from server import liveops,activities
from server.storage import Store
from server.state import stack_count
from server.item_actions import handle

class RecruitBoxesTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');self.s.create_player(1,'Tester')
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_sp_boxes_select_correct_amount_and_do_not_merge(self):
  for amount in (10,20):
   p=self.s.player(1);r={'entityId':351,'count':1,'extra':{'id':90000000+amount}}
   self.assertEqual(liveops.rewards([r])[0],r);desc=liveops.desc([r]);self.assertEqual(desc,f'351_id_{90000000+amount}x1')
   scores=[100];options={'scores':scores,'boxes':[[r]],'pool':[{'entityId':91,'count':1,'weight':1}]}
   cfg=liveops.validate_activity('scorePoint2',{'enabled':True,'options':options});liveops.put(self.s,'activity:scorePoint2',cfg)
   p['privateActivities']['weekly']['score']['scorePoint2']=100;p['privateActivities']['weekly']['boxes']['scorePoint2']={};self.s.save(p)
   result=activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':'scorePoint2','score':100});self.assertEqual(result['_temp']['entityCountMap'],{f'351_id_{90000000+amount}':1})
  p=self.s.player(1);boxes=[x for x in p['bag']['items'].values() if x['kindId']==351 and x['kindName'].startswith('Rương chọn SP')];self.assertEqual(len(boxes),2)
  for item in boxes:
   amount=10 if '10 mảnh' in item['kindName'] else 20
   payload={'sourceBundle':str(Path('client/main.decoded.js').resolve()),'profile':p,'checkBoxes':True,'checkTeam':True,'boxIndex':item['idx'],'boxResult':{'_temp':{'entityCountMap':{f'351_id_{90000000+amount}':1}}}}
   client=subprocess.run(['node','tests/fixtures/client_profile.cjs'],input=json.dumps(payload),text=True,capture_output=True);self.assertEqual(client.returncode,0,client.stderr)
   view=json.loads(client.stdout)['boxViews'];self.assertEqual(len(view['selection']['itemItems']),20);self.assertEqual(view['result']['dropList'][0]['extra']['id'],90000000+amount)
   before=stack_count(self.s.player(1),50550)
   handle(self.s,1,'logic.playerHandler.selectBoxReward',{'bagIndex':item['idx'],'itemCount':1,'rewardIdxs':[0],'clientContentRevision':16})
   self.assertEqual(stack_count(self.s.player(1),50550),before+amount)
 def test_original_style_hero_box_awards_a_hero(self):
  from server.adventure import grant
  p=self.s.player(1);before=set(p['team']['roles']);reward={'entityId':351,'count':1,'extra':{'id':90000030}}
  self.assertEqual(grant(p,[reward]),{'351_id_90000030':1});self.s.save(p)
  box=next(x for x in p['bag']['items'].values() if x.get('kindName')=='Rương chọn tướng SP')
  handle(self.s,1,'logic.playerHandler.selectBoxReward',{'bagIndex':box['idx'],'itemCount':1,'rewardIdxs':[0],'clientContentRevision':16})
  p=self.s.player(1);new=set(p['team']['roles'])-before;self.assertEqual(len(new),1);self.assertEqual(p['team']['roles'][next(iter(new))]['kindId'],105504)
 def test_box_id_is_whitelisted(self):
  with self.assertRaises(ValueError):liveops.rewards([{'entityId':351,'count':1,'extra':{'id':123}}])
