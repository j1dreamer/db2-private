import json,subprocess,unittest
from pathlib import Path
from server.profile import table,new_profile
from server.battle import simulate,build_team
from server import endless

class EndlessExtensionTests(unittest.TestCase):
 def test_last_floor_and_templates(self):
  maps=endless.maps();self.assertEqual(max(r['no'] for r in maps.values() if r['bmapId']==401),5000)
  for n in (3701,3800,3801,5000):
   row=maps[40000+n];base=maps[40000+3601+(n-3701)%100];self.assertEqual(row['mobZone1'],base['mobZone1']);self.assertEqual(row['coin'],371900+100*(n-3700))
  self.assertEqual(len({r['kindId'] for r in table('smap')}),len(table('smap')))
 def test_extended_floor_in_combat_engine(self):
  p=new_profile(1,1,'Tester','tester');role=p['team']['roles']['1'];role['level']=100;role['attr'].update(hp=10**14,atk=10**14,hit=10**8,dodge=10**6)
  team=build_team(p,[1])
  base=simulate({'team':team,'smapId':43601,'seed':123,'auto':True});out=simulate({'team':team,'smapId':43701,'seed':123,'auto':True});self.assertEqual((out['isWin'],out['tickNumber']),(base['isWin'],base['tickNumber']))
 def test_native_client_generates_same_floor_rows_once(self):
  script=Path('tools/private_server_config.js').read_text()
  code='''const vm=require('vm');const source=process.argv[1];let map={},parent={smaps:[]};for(let n=3601;n<=3700;n++)map[40000+n]={kindId:40000+n,no:n,bmapId:401,coin:200,mobZone1:[n],bmap:parent};let D={smap:{data:map},bmap:{data:{401:parent}}},E={},C={PLAYER:{FUNS:{}},ROLE:{CONSTS:{}},EQUIPMENTS:{CONSTS:{}}},sock={};let sandbox={window:{__require:n=>({dataApi:D,buildExt:E,serverConfig:C,socket:sock}[n])},cc:{Canvas:{instance:null},sys:{localStorage:{removeItem(){}}}},console};vm.runInNewContext(source,sandbox);sandbox.window.DB2PrivateServerConfig.apply({runtimeConfig:{version:15,maxAwake:20,equipmentSlots:5,endlessMaxFloor:5000}});sandbox.window.DB2PrivateServerConfig.apply({});let x=map[45000];if(!x||x.no!==5000||x.mobZone1[0]!==3700||x.coin!==501900||parent.smaps.length!==1300)throw Error('Bad client extension');'''
  r=subprocess.run(['node','-e',code,script],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)
