import json,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
from server.storage import Store
from server.state import fingerprint
from server.tasks import metrics
from server.inventory import entity,active
from server.profile import table
import re

class FastRefreshTest(unittest.TestCase):
 def setUp(self):
  self.t=tempfile.TemporaryDirectory();self.s=Store(Path(self.t.name)/'db');self.s.register('tester','password');self.s.create_player(1,'Hero')
 def tearDown(self):self.s.db.close();self.t.cleanup()
 def test_task_metrics_match_independent_original_calculations(self):
  p=self.s.player(1)
  for i in range(100):p['bag']['items'][str(1000+i)]={'idx':1000+i,'kindId':20001 if i%2 else 60101,'count':i+1}
  actual=metrics(self.s,p);items=[x for x in p['bag']['items'].values() if active(x)];roles=list(p['team']['roles'].values());equip=[x for r in roles for x in r['equipments'].values() if isinstance(x,dict) and x.get('kindId')]
  for row in table('task'):
   for key in (row.get('require') or {}):
    match=re.fullmatch(r'(roleColor|roleStar|roleLevel|evoItemLevel|haveStone|shipStar)(\d+)Count',key)
    if not match:continue
    kind,n=match.groups();n=int(n)
    if kind=='roleColor':expected=sum(entity(x['kindId'])['color']>=n for x in roles)
    elif kind=='roleStar':expected=sum(x['star']>=n for x in roles)
    elif kind=='roleLevel':expected=sum(x['level']>=n for x in roles)
    elif kind=='evoItemLevel':expected=sum(entity(x['kindId'])['type']=='evolutionItem' and x.get('level',0)>=n for x in equip)
    elif kind=='haveStone':expected=sum(x.get('count',1) for x in items+equip if entity(x['kindId'])['type']=='stone' and entity(x['kindId'])['level']>=n)
    else:expected=sum(entity(x['kindId'])['type']=='ship' and x.get('star',0)>=n for x in items)
    self.assertEqual(actual[key],expected,key)
 def test_refresh_persists_changes_even_when_a_refresh_returns_false(self):
  def changed(p):p['expedition']['privateTest']='saved';return False
  with patch('server.expedition.refresh',side_effect=changed):self.s.player(1)
  data=json.loads(self.s.db.execute('SELECT data FROM players WHERE account=1').fetchone()[0]);self.assertEqual(data['expedition']['privateTest'],'saved')
 def test_refresh_exception_resets_snapshot_context_and_rolls_back(self):
  def fail(p):p['expedition']['privateTest']='discard';raise ValueError('test')
  before=fingerprint({'v':1})
  with patch('server.expedition.refresh',side_effect=fail),self.assertRaises(ValueError):self.s.player(1)
  self.assertEqual(fingerprint({'v':1}),before);self.assertNotEqual(fingerprint({'v':1}),fingerprint({'v':2}))
  data=json.loads(self.s.db.execute('SELECT data FROM players WHERE account=1').fetchone()[0]);self.assertNotIn('privateTest',data['expedition'])
