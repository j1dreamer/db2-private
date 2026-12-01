import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server.admin import Admin
from server.inventory import insert
from server import activities,recruit_ranking

class RecruitRankingTests(unittest.TestCase):
 def setUp(self):
  self.tmp=tempfile.TemporaryDirectory();self.s=Store(Path(self.tmp.name)/'db');self.admin=Admin(self.s,'x',lambda:[],lambda:None)
  for i in range(1,4):
   self.s.register('tester'+str(i),'password');p=self.s.create_player(i,'Player'+str(i));insert(p,91,20);self.s.save(p)
  self.options={'scores':[10,100],'boxes':[[{'entityId':119,'count':1}],[{'entityId':120,'count':1}]],'pool':[{'entityId':119,'count':1,'weight':1}],'ranking':[{'rankBegin':1,'rankEnd':1,'limit':100,'rewards':[{'entityId':120,'count':2}]},{'rankBegin':2,'rankEnd':3,'limit':20,'rewards':[{'entityId':119,'count':3}]}]}
  self.admin.mutate({'action':'activity_config','id':'scorePoint2','version':0,'enabled':True,'options':self.options})
 def tearDown(self):self.s.db.close();self.tmp.cleanup()
 def test_admin_can_reopen_ranking_as_rank_rules(self):
  template=next(x for x in self.admin.templates() if x['id']=='scorePoint2')
  self.assertEqual(template['rewards'],[]);self.assertEqual(len(template['options']['ranking']),2)
 def test_finish_once_and_respect_score(self):
  for player,times in ((1,10),(2,1),(3,10)):
   activities.handle(self.s,player,'logic.playerHandler.scorePoint',{'activityName':'scorePoint2','times':times})
  end=self.s.db.execute('SELECT end FROM recruit_periods').fetchone()[0]
  with patch('time.time',return_value=end+1):
   recruit_ranking.settle(self.s);recruit_ranking.settle(self.s)
  mails=[self.s.player(i)['extra']['mails'] for i in (1,2,3)]
  self.assertEqual([len(x) for x in mails],[1,0,1]);self.assertEqual(mails[0][0]['dropList'][0]['entityId'],120);self.assertEqual(mails[2][0]['dropList'][0]['entityId'],119)
  self.assertEqual(self.s.db.execute('SELECT count(*) FROM audit WHERE action="recruit_settlement"').fetchone()[0],1)
 def test_backfill_migrates_existing_scores_once(self):
  p=self.s.player(1);p['privateActivities']['weekly']['score']['scorePoint2']=120;self.s.save(p)
  recruit_ranking.backfill(self.s);recruit_ranking.backfill(self.s)
  row=self.s.db.execute("SELECT score FROM recruit_scores WHERE name='scorePoint2' AND player=?",(p['id'],)).fetchone()
  self.assertEqual(row['score'],120)
  self.assertEqual(self.s.db.execute("SELECT count(*) FROM recruit_scores WHERE name='scorePoint2'").fetchone()[0],1)
 def test_full_mailbox_does_not_partially_settle(self):
  activities.handle(self.s,1,'logic.playerHandler.scorePoint',{'activityName':'scorePoint2','times':10})
  p=self.s.player(1);p['extra']['mails']=[{'_id':str(i)} for i in range(200)];self.s.save(p)
  end=self.s.db.execute('SELECT end FROM recruit_periods').fetchone()[0]
  with patch('time.time',return_value=end+1):recruit_ranking.settle(self.s)
  self.assertEqual(self.s.db.execute('SELECT settled FROM recruit_periods').fetchone()[0],0)
  p=self.s.player(1);p['extra']['mails']=[];self.s.save(p)
  with patch('time.time',return_value=end+1):recruit_ranking.settle(self.s)
  self.assertEqual(self.s.db.execute('SELECT settled FROM recruit_periods').fetchone()[0],1)
  self.assertEqual(len(self.s.player(1)['extra']['mails']),1)
 def test_ranking_validation_prevents_overlapping_bands(self):
  with self.assertRaises(ValueError):recruit_ranking.validate([{'rankBegin':1,'rankEnd':2,'rewards':[{'entityId':119,'count':1}]},{'rankBegin':2,'rankEnd':3,'rewards':[{'entityId':119,'count':1}]}])
