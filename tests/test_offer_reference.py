import datetime,json,subprocess,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server import activities,commerce,offer_shops,liveops
from server.offer_reference import presets,topup_preset
from server.inventory import insert
from server.state import stack_count
from server.storage import Store

class OfferReferenceTests(unittest.TestCase):
 def test_visible_presets(self):
  rows=presets();self.assertEqual(len(rows),8);self.assertTrue(all(len(x['rows'])==6 for x in rows))
  self.assertEqual([x['rows'][1]['rewards'][0]['entityId'] for x in rows],[91,92,120,312,331,701,342,22001])
  self.assertEqual([x['limit'] for x in rows[2]['rows']],[1,1,1,3,6,30])
  self.assertEqual([x['limit'] for x in rows[3]['rows']],[1,1,1,3,6,10])
  self.assertEqual(rows[2]['rows'][5]['rewards'][0]['count'],50)
  self.assertEqual(rows[2]['rows'][5]['rewards'][1]['count'],100)
  self.assertEqual([r['price'] for r in rows[0]['rows']],[0,128,328,648,1000,2000])
  self.assertEqual(topup_preset()['requirement']['target'],10000)
  self.assertEqual(rows[6]['rows'][5]['rewards'][1]['count'],4000000)
  liveops.rewards(rows[6]['rows'][5]['rewards'])
  with self.assertRaises(ValueError):liveops.rewards([{'entityId':22001,'count':1000001}])
 def test_voucher_spend_counts_only_successful_purchases(self):
  with tempfile.TemporaryDirectory() as tmp:
   s=Store(Path(tmp)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;insert(p,2,10000);s.save(p);now=int(time.time())
   shop={**presets()[5],'enabled':True,'version':0,'limitPeriod':'daily','schedule':{'start':now-60,'end':now+3600,'repeat':'none','until':0}}
   with s.transaction():offer_shops.save(s,shop)
   event=liveops.event_save({**topup_preset(),'id':'TOPUP_TEST','enabled':True,'start':now-60,'end':now+3600})
   s.db.execute('INSERT INTO events VALUES(?,?)',(event['id'],json.dumps(event)))
   row=offer_shops.config(s)['shops'][0]['rows'][1]
   commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':row['id']})
   self.assertEqual(liveops.event_progress(s,s.player(1),event),128)
   with self.assertRaises(ValueError):commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':row['id']})
   self.assertEqual(liveops.event_progress(s,s.player(1),event),128)
   self.assertEqual(s.player(1)['activity']['map']['TOPUP_TEST']['leftResId'],2)
   s.db.close()
 def test_limited_and_grouped_shops_free_and_paid(self):
  with tempfile.TemporaryDirectory() as tmp:
   s=Store(Path(tmp)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;insert(p,2,10000);s.save(p)
   now=int(time.time())
   for i,preset in enumerate((presets()[0],presets()[2])):
    body={**preset,'enabled':True,'version':i,'limitPeriod':'daily','schedule':{'start':now-60,'end':now+3*86400,'repeat':'none','until':0}}
    with s.transaction():offer_shops.save(s,body)
   p=s.player(1);limited=p['activity']['map']['privateOfferShop_x7_daily_black'];grouped=p['activity']['map']['privateOfferShop_x7_recruit']
   self.assertEqual((limited['resId'],limited['leftResId'],limited['itemResId']),(109,4,2));self.assertEqual((grouped['resId'],grouped['itemResId']),(135,1));self.assertEqual(limited['rewards'][0]['status'],2)
   fixture=Path(__file__).parent/'fixtures/client_profile.cjs';r=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkManagedEvents':True,'checkTeam':True}),text=True,capture_output=True);self.assertEqual(r.returncode,0,r.stderr)
   views=json.loads(r.stdout)['managedEvents']['activitys'];self.assertTrue(any(x['name']=='privateOfferShop_x7_daily_black' for x in views));pack=next(x for x in views if x['name']=='packActivity');self.assertTrue(any(x['name']=='privateOfferShop_x7_recruit' for x in pack['activityItems']))
   before=p['gem'];activities.claim_batch(s,1,['privateOfferShop_x7_daily_black'],[0]);self.assertEqual(s.player(1)['gem'],before+50)
   with self.assertRaises(ValueError):activities.claim_batch(s,1,['privateOfferShop_x7_daily_black'],[0])
   record=offer_shops.config(s)['shops'][0]['rows'][1];before=s.player(1);old=stack_count(before,91);voucher=stack_count(before,2);old_gem=before['gem'];old_vip=before['vip']['topUpGem'];commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':record['id']});after=s.player(1)
   self.assertEqual(stack_count(after,91),old+2);self.assertEqual(stack_count(after,2),voucher-128);self.assertEqual(after['gem'],old_gem+1280);self.assertEqual(after['vip']['topUpGem'],old_vip+1280)
   with patch('time.time',return_value=now+86400):self.assertEqual(s.player(1)['activity']['map']['privateOfferShop_x7_daily_black']['rewards'][0]['status'],2)
   s.db.close()
