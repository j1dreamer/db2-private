import json,subprocess,unittest
from pathlib import Path
from tools.client_patches import patch_eng_ui_repairs
from tools.client_refresh import guard_home_repeat_callback
ROOT=Path(__file__).resolve().parents[1]
class EngUITests(unittest.TestCase):
 def test_repeat_reward_response_does_not_update_destroyed_or_replaced_home(self):
  source=guard_home_repeat_callback((ROOT/'client/main.decoded.js').read_text())
  self.assertEqual(guard_home_repeat_callback(source),source)
  script=r'''const fs=require('fs'),vm=require('vm'),assert=require('assert');const src=fs.readFileSync(0,'utf8');const m=src.match(/Y\.updateRepeatReceiveActivityTime\(function\(\) \{\n([\s\S]*?)\n\}\);/);assert(m);let calls=0;const home={node:{activeInHierarchy:true,valid:true},update_(){calls++}},ne={instance:home},cc={isValid:n=>!!n&&n.valid},Y={updateRepeatReceiveActivityTime(fn){this.reply=fn}},l=home;vm.runInNewContext('Y.updateRepeatReceiveActivityTime(function(){'+m[1]+'});',{Y,l,ne,cc});Y.reply();assert.equal(calls,1);home.node.activeInHierarchy=false;Y.reply();home.node.activeInHierarchy=true;home.node.valid=false;Y.reply();home.node.valid=true;ne.instance={};Y.reply();assert.equal(calls,1);'''
  r=subprocess.run(['node','-e',script],input=source,text=True,capture_output=True);self.assertEqual(r.returncode,0,r.stderr)
 def test_vip_deferred_lifecycle_and_empty_cosmetic_reward(self):
  source=patch_eng_ui_repairs((ROOT/'client/main.decoded.js').read_text())
  r=subprocess.run(['node',str(ROOT/'tests/fixtures/eng_ui_lifecycle.cjs')],input=json.dumps({'source':source}),text=True,capture_output=True)
  self.assertEqual(r.returncode,0,r.stderr);self.assertTrue(all(json.loads(r.stdout).values()))
 def test_private_gm_interactions_entitlement_errors_and_revocation(self):
  r=subprocess.run(['node',str(ROOT/'tests/fixtures/private_gm_ui.cjs')],capture_output=True,text=True)
  self.assertEqual(r.returncode,0,r.stderr);self.assertTrue(all(json.loads(r.stdout).values()))
