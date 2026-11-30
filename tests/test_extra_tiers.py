import tempfile,unittest
from pathlib import Path
from server.storage import Store
from server.admin import Admin
from server import activities,commerce,economy
from server.inventory import insert
from server.state import stack_count

class ExtraTiersTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.store=Store(Path(self.tmp.name)/'db');self.store.register('tester','password');p=self.store.create_player(1,'Tester');p['level']=100;p['privateActivities']['saved']=1000;self.store.save(p);self.admin=Admin(self.store,'x',lambda:[],lambda *args:None)
 def tearDown(self):self.store.db.close();self.tmp.cleanup()
 def test_add_claim_once_and_protect_claimed_tier(self):
  name='saveGemUpgradeLevel';t=next(x for x in self.admin.templates() if x['id']==name)
  tiers=[{'needMap':{'saveGemUpgradeLevelSaveGem':1000,'playerLevel':50},'items':[{'entityId':119,'count':3}]},{'needMap':{'saveGemUpgradeLevelSaveGem':1000,'playerLevel':80},'items':[{'entityId':120,'count':1}]}]
  body={'action':'activity_config','id':name,'version':0,'enabled':True,'rewards':[r['items'] for r in t['rewards']],'extraTiers':tiers}
  self.admin.mutate(body);p=self.store.player(1);activities.refresh(self.store,p);self.store.save(p);self.assertEqual([r['status'] for r in p['activity']['map'][name]['rewards']],[2,2,2,2]);before=stack_count(p,119)
  activities.claim_batch(self.store,1,[name],[2]);p=self.store.player(1);self.assertEqual(stack_count(p,119),before+3);self.assertEqual(p['activity']['map'][name]['rewards'][2]['status'],3)
  with self.assertRaises(ValueError):activities.claim_batch(self.store,1,[name],[2])
  body.update(version=1,extraTiers=tiers[:1]);self.admin.mutate(body)
  body.update(version=2,extraTiers=[])
  with self.assertRaisesRegex(ValueError,'đã có người nhận'):self.admin.mutate(body)
 def test_edit_builtin_threshold_and_preserve_claim(self):
  name='saveGemUpgradeLevel';t=next(x for x in self.admin.templates() if x['id']==name)
  needs=[dict(r['needMap']) for r in t['rewards']];needs[0]['playerLevel']=120
  body={'action':'activity_config','id':name,'version':0,'enabled':True,'rewards':[r['items'] for r in t['rewards']],'tierNeeds':needs}
  self.admin.mutate(body);p=self.store.player(1)
  self.assertEqual(p['activity']['map'][name]['rewards'][0]['status'],1)
  with self.assertRaises(ValueError):activities.claim_batch(self.store,1,[name],[0])
  p['level']=120;self.store.save(p);activities.claim_batch(self.store,1,[name],[0])
  needs[0]['playerLevel']=1;body['version']=1;self.admin.mutate(body)
  self.assertEqual(self.store.player(1)['activity']['map'][name]['rewards'][0]['status'],3)
  with self.assertRaises(ValueError):activities.claim_batch(self.store,1,[name],[0])
 def test_login_tier_edit_preserves_advanced_marker_and_gate(self):
  name='privateLogin';t=next(x for x in self.admin.templates() if x['id']==name)
  needs=[dict(r['needMap']) for r in t['rewards']];needs[0]['loginDays2']=2
  body={'action':'activity_config','id':name,'version':0,'enabled':True,'rewards':[r['items'] for r in t['rewards']],'tierNeeds':needs}
  self.admin.mutate(body);rows=self.store.player(1)['activity']['map'][name]['rewards']
  self.assertEqual(rows[0]['status'],1);self.assertTrue(rows[7]['isAdvanced']);self.assertEqual(rows[7]['needMap']['buyGoods_1'],1)
 def test_voucher_only_enforced(self):
  economy.save(self.store,{'section':'goods','id':1,'version':0,'name':'Ticket','cost':300,'point':3,'limit':2,'enabled':True,'allowGem':False,'rewards':[{'entityId':119,'count':1}]})
  p=self.store.player(1);self.assertEqual(commerce.catalog(p,self.store)['1']['privateCostGem'],0)
  with self.assertRaisesRegex(ValueError,'chỉ đổi bằng vé'):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':1,'costGem':300})
  before=stack_count(p,119);insert(p,1,3);self.store.save(p);commerce.handle(self.store,1,'logic.playerHandler.costTopUpPoint2',{'goodsId':1});self.assertEqual(stack_count(self.store.player(1),119),before+1)
