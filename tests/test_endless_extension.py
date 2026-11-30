import json,subprocess,tempfile,unittest
from pathlib import Path
from server.profile import table,new_profile
from server.battle import simulate,build_team
from server.storage import Store
from server import endless

class EndlessExtensionTests(unittest.TestCase):
 def test_generated_floors_have_distinct_mobs(self):
  maps=endless.maps();self.assertEqual(max(r['no'] for r in maps.values() if r['bmapId']==401),5000)
  for n in (3701,3710,3801,5000):
   row=maps[40000+n];self.assertEqual(row['mobZone1'][0],90000000+n*100+11);self.assertEqual(row['coin'],371900+100*(n-3700));self.assertEqual(row['showBossId'],row['mobZone2'][-1])
  self.assertEqual(len({r['kindId'] for r in table('smap')}),len(table('smap')))
 def test_client_generation_growth_and_peak(self):
  script=Path('tools/private_server_config.js').read_text()
  code='''const vm=require('vm');const source=process.argv[1];let parent={smaps:[]},map={43700:{kindId:43700,no:3700,bmapId:401,coin:200,mobZone1:[101],mobZone2:[102],bmap:parent}},mob={data:{101:{kindId:101,hp:1000,atk:500,def:100,mdef:100},102:{kindId:102,hp:1000,atk:500,def:100,mdef:100}},findById(id){return this.data[id]}};let D={smap:{data:map},mob,bmap:{data:{401:parent}}},E={},C={PLAYER:{FUNS:{}},ROLE:{CONSTS:{}},EQUIPMENTS:{CONSTS:{}}},sock={request(route,args){return args;}};let sandbox={window:{__require:n=>({dataApi:D,buildExt:E,serverConfig:C,socket:sock}[n])},cc:{Canvas:{instance:null},sys:{localStorage:{removeItem(){}}}},console};vm.runInNewContext(source,sandbox);sandbox.window.DB2PrivateServerConfig.apply({runtimeConfig:{version:15,maxAwake:20,equipmentSlots:5,endlessMaxFloor:5000,endlessRevision:2}});sandbox.window.DB2PrivateServerConfig.apply({});let a=mob.findById(map[43701].mobZone1[0]),b=mob.findById(map[43709].mobZone1[0]),peak=mob.findById(map[43710].mobZone1[0]),last=mob.findById(map[45000].mobZone1[0]);if(!(a.hp<b.hp&&peak.hp>b.hp&&last.hp>peak.hp)||parent.smaps.length!==1300||sock.request('logic.endlessHandler.begin',{}).endlessDataRevision!==2)throw Error('Bad growth or handshake');'''
  r=subprocess.run(['node','-e',code,script],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)
 def test_old_client_blocked_and_new_client_can_begin(self):
  with tempfile.TemporaryDirectory() as folder:
   store=Store(Path(folder)/'db');store.register('tester','password');p=store.create_player(1,'Tester');p['level']=100;p['endless']['topPassId']=3700;store.save(p)
   args={'bmapId':401,'smapId':43701,'teamIndexs':[1],'shipIdxs':[]}
   with self.assertRaisesRegex(ValueError,'cập nhật client'):endless.begin(store,1,args)
   result=endless.begin(store,1,{**args,'endlessDataRevision':2});self.assertGreater(result['_temp']['seed'],0);store.db.close()
 def test_new_floor_combat_runs(self):
  p=new_profile(1,1,'Tester','tester');role=p['team']['roles']['1'];role['level']=100;role['attr'].update(hp=10**14,atk=10**14,hit=10**8,dodge=10**6)
  out=simulate({'team':build_team(p,[1]),'smapId':43701,'seed':123,'auto':True});self.assertIn('isWin',out);self.assertGreater(out['tickNumber'],0)
