import datetime,tempfile,time,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server import offer_shops,commerce,activities
from server.inventory import insert
from server.state import stack_count

class NewHeroShopTests(unittest.TestCase):
 def test_free_purchase_daily_rotation_and_close(self):
  with tempfile.TemporaryDirectory() as d:
   s=Store(Path(d)/'db');s.register('tester','password');p=s.create_player(1,'Tester');p['level']=80;insert(p,2,100);s.save(p)
   now=int(time.time());data={'id':'hero','name':'Hero Mới','kind':'newHero','enabled':True,'version':0,'limitPeriod':'daily','heroes':[105204,105304],'schedule':{'start':now-100,'end':now+4*86400,'repeat':'none','until':0},'rows':[{'currency':'free','price':0,'limit':1,'rewards':[{'entityId':23001,'count':30}]},{'currency':'voucher','price':5,'limit':1,'rewards':[{'entityId':712,'count':1}],'rotationRewards':[{'entityId':712,'count':1},{'entityId':708,'count':1}]}]}
   with s.transaction():offer_shops.save(s,data)
   p=s.player(1);event=p['activity']['map']['topUpMoneyNewRole_hero'];self.assertEqual(event['classId'],52);self.assertEqual(event['rewards'][0]['status'],2);self.assertTrue(event['rewards'][1]['dropListDesc'].startswith('712x1'))
   import json,subprocess
   fixture=Path(__file__).parent/'fixtures/client_profile.cjs';view=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkHome':True,'checkNewHero':True}),text=True,capture_output=True)
   self.assertEqual(view.returncode,0,view.stderr);self.assertTrue(json.loads(view.stdout)['home']['isHaveActivityNewRole'])
   before=stack_count(p,23001);activities.claim_batch(s,1,['topUpMoneyNewRole_hero'],[0]);self.assertEqual(stack_count(s.player(1),23001),before+30)
   with self.assertRaises(ValueError):activities.claim_batch(s,1,['topUpMoneyNewRole_hero'],[0])
   row=offer_shops.config(s)['shops'][0]['rows'][1];commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':row['id']})
   with self.assertRaises(ValueError):commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':row['id']})
   with patch('time.time',return_value=now+86400):
    p=s.player(1);event=p['activity']['map']['topUpMoneyNewRole_hero'];self.assertEqual(event['classId'],53);self.assertEqual(event['rewards'][0]['status'],2);self.assertTrue(event['rewards'][1]['dropListDesc'].startswith('708x1'))
    commerce.handle(s,1,'logic.playerHandler.costTopUpPoint',{'goodsId':row['id']});self.assertEqual(stack_count(s.player(1),708),1)
   with patch('time.time',return_value=now+5*86400):self.assertNotIn('topUpMoneyNewRole_hero',s.player(1)['activity']['map'])
   s.db.close()
