import json,subprocess,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server import activities,commerce,liveops,mail,offer_shops,recruit_ranking,recruit_reference
from server.inventory import insert
from server.state import stack_count
from server.storage import Store

class RecruitX7Tests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.s.register('tester','password');p=self.s.create_player(1,'Tester');p['level']=80;insert(p,2,5000);self.s.save(p);self.now=int(time.time())
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_rates_and_individual_amounts(self):
  rows=liveops.score_pool(self.s,'scorePoint2');self.assertEqual(len(rows),13);self.assertEqual(sum(r['weight'] for r in rows),9980)
  self.assertEqual([round(r['weight']*100/9980,2) for r in rows],[.1,.4,1.,1.3,10.02,5.01,3.01,9.02,18.04,13.03,13.03,13.03,13.03])
  self.assertEqual(len(liveops.score_pool(self.s,'scorePoint3')),10);self.assertTrue(all(x['count']==5 and x['weight']==1 for x in liveops.score_pool(self.s,'scorePoint3')))
  fixture=Path('tests/fixtures/client_profile.cjs');run=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':self.s.player(1),'checkEvents':True,'checkTeam':True,'checkRecruitPools':True}),text=True,capture_output=True);self.assertEqual(run.returncode,0,run.stderr);views=json.loads(run.stdout)['eventViews']['recruitPools'];self.assertEqual(len(views['scorePoint2']['dropViewItems']),13);self.assertEqual(len(views['scorePoint3']['dropViewItems']),10);self.assertEqual(views['scorePoint3']['dropViewItems'][0]['rate'],'10.00')
  info=self.s.player(1)['activity']['scorePointInfoMap']['scorePoint2']['activityItem'];self.assertEqual([r['limit'] for r in info['rewards']],[3000,2500,2000]);self.assertEqual(info['rewards'][0]['dropListDesc'],'351_id_90000030x3,354x800,39x100')
  self.assertEqual(json.loads(info['needScoresDesc']),[100,300,500,1000,2000,5000,10000,20000]);self.assertEqual(info['boxDropListDescs'],[liveops.desc(x) for x in recruit_reference.milestones('scorePoint2')])
 def test_all_eight_milestones_grant_correct_box_and_ticket_once(self):
  for name,ticket in [('scorePoint2',91),('scorePoint3',92)]:
   p=self.s.player(1);p['privateActivities']['weekly']['score'][name]=20000;self.s.save(p)
   for score,loot in zip(recruit_reference.SCORES,recruit_reference.milestones(name)):
    before=stack_count(self.s.player(1),ticket)
    result=activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':score})
    self.assertEqual(result['_temp']['entityCountMap'][str(ticket)],loot[1]['count'])
    self.assertEqual(result['_temp']['entityCountMap']['351_id_'+str(loot[0]['extra']['id'])],1)
    self.assertEqual(stack_count(self.s.player(1),ticket),before+loot[1]['count'])
    with self.assertRaises(ValueError):activities.handle(self.s,1,'logic.playerHandler.receiveScorePointBoxReward',{'activityName':name,'score':score})
 def test_original_client_shows_dynamic_hero_box_name(self):
  from tools.client_refresh import fix_recruit_custom_box_names
  source=fix_recruit_custom_box_names(Path('client/main.decoded.js').read_text());path=Path(self.tmp.name)/'client.js';path.write_text(source)
  payload={'sourceBundle':str(path),'profile':self.s.player(1),'checkEvents':True,'checkTeam':True,'checkRecruitPools':True}
  client=subprocess.run(['node','tests/fixtures/client_profile.cjs'],input=json.dumps(payload),text=True,capture_output=True);self.assertEqual(client.returncode,0,client.stderr)
  rows=json.loads(client.stdout)['eventViews']['recruitPools']['scorePoint2']['dropViewItems'];self.assertEqual(rows[0]['entityName'],'Rương chọn tướng SP')
 def test_automatic_shops_follow_their_events(self):
  p=self.s.player(1);black='privateOfferShop_auto_x7_daily_black';gold='privateOfferShop_auto_x7_daily_saiyan';self.assertIn(black,p['activity']['map']);self.assertIn(gold,p['activity']['map'])
  goods=offer_shops.active_shops(self.s);shop=next(x for x in goods if x['id']=='auto_x7_daily_black');old=stack_count(p,91);commerce.handle(self.s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':shop['rows'][1]['id']});self.assertEqual(stack_count(self.s.player(1),91),old+2)
  with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':shop['rows'][1]['id']})
  liveops.put(self.s,'activity:scorePoint2',{'enabled':False});p=self.s.player(1);self.assertNotIn(black,p['activity']['map']);self.assertIn(gold,p['activity']['map'])
  with self.assertRaises(ValueError):commerce.handle(self.s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':shop['rows'][2]['id']})
 def test_black_rank_rewards_settle_once_at_end(self):
  p=self.s.player(1);weekly=p['privateActivities']['weekly'];weekly['score']['scorePoint2']=3000
  _,_,_,_,ws,we=activities.periods()
  with self.s.transaction():recruit_ranking.record(self.s,p,'scorePoint2',weekly,ws,we);self.s.save(p)
  with patch('time.time',return_value=we/1000+1):recruit_ranking.settle(self.s);recruit_ranking.settle(self.s)
  mails=self.s.player(1)['extra']['mails'];self.assertEqual(len(mails),1)
  self.assertEqual([(r['entityId'],r['count']) for r in mails[0]['dropList']],[(351,3),(354,800),(39,100)]);self.assertEqual(mails[0]['dropList'][0]['extra']['id'],90000030)
  mail.handle(self.s,1,'logic.mailHandler.receive',{'mailId':mails[0]['_id'],'isSys':True});p=self.s.player(1);boxes=[x for x in p['bag']['items'].values() if x.get('kindName')=='Rương chọn tướng SP'];self.assertEqual(sum(x['count'] for x in boxes),3);self.assertEqual(stack_count(p,354),800)
 def test_existing_custom_pools_migrate_once_without_resetting_milestones(self):
  custom={'enabled':True,'options':{'scores':[20,100],'boxes':[[{'entityId':119,'count':1}],[{'entityId':120,'count':2}]],'pool':[{'entityId':101,'count':1,'extra':{},'weight':1}]}}
  liveops.put(self.s,'activity:scorePoint2',custom);liveops.put(self.s,'activity:scorePoint3',custom)
  p=self.s.player(1);p['privateActivities']['weekly']['score']['scorePoint2']=100;p['privateActivities']['weekly']['boxes']['scorePoint2']={'100':True};self.s.save(p)
  recruit_reference.apply_once(self.s)
  self.assertTrue(self.s.player(1)['activity']['scorePointInfoMap']['scorePoint2']['receivedScoreMap']['100'])
  a=liveops.configured(self.s,'scorePoint2');b=liveops.configured(self.s,'scorePoint3')
  self.assertEqual(a['options']['scores'],recruit_reference.SCORES);self.assertEqual(a['options']['boxes'],recruit_reference.milestones('scorePoint2'));self.assertEqual(len(a['options']['pool']),13);self.assertEqual(len(b['options']['pool']),10)
  self.assertEqual(a['options']['ranking'][0]['rewards'][0]['entityId'],351)
  a['options']['pool'][0]['weight']=999;liveops.put(self.s,'activity:scorePoint2',a);recruit_reference.apply_once(self.s)
  self.assertEqual(liveops.configured(self.s,'scorePoint2')['options']['pool'][0]['weight'],999)
 def test_no_duplicate_when_existing_ticket_shop(self):
  from server.offer_reference import presets
  shop={**presets()[0],'id':'OLD','enabled':False,'version':0,'limitPeriod':'daily','schedule':{'start':self.now-1,'end':self.now+3600,'repeat':'none','until':0}}
  with self.s.transaction():offer_shops.save(self.s,shop)
  p=self.s.player(1);self.assertIn('privateOfferShop_OLD',p['activity']['map']);self.assertNotIn('privateOfferShop_auto_x7_daily_black',p['activity']['map'])
  self.assertEqual(len([s for s in offer_shops.active_shops(self.s) if any(r['rewards'][0]['entityId']==91 for r in s['rows'] if r['currency']!='free')]),1)
