import base64,json,struct,subprocess,tempfile,time,unittest,zlib
from pathlib import Path
from unittest.mock import patch
from aiohttp.test_utils import TestClient,TestServer
from server.app import create_app
from server.storage import Store
from server import offer_shops,commerce

def png_chunk(name,data):return struct.pack('>I',len(data))+name+data+struct.pack('>I',zlib.crc32(name+data)&0xffffffff)
PNG=base64.b64encode(b'\x89PNG\r\n\x1a\n'+png_chunk(b'IHDR',struct.pack('>IIBBBBB',1,1,8,6,0,0,0))+png_chunk(b'IDAT',zlib.compress(b'\x00\x00\x00\x00\xff'))+png_chunk(b'IEND',b'')).decode()
class EventIconsTests(unittest.IsolatedAsyncioTestCase):
 async def asyncSetUp(self):
  self.tmp=tempfile.TemporaryDirectory();app=create_app(self.tmp.name,admin_token='test');self.store=next(v for v in app.values() if isinstance(v,Store));self.client=TestClient(TestServer(app));await self.client.start_server();self.h={'Authorization':'Bearer test'};self.store.register('tester','password');self.store.create_player(1,'Tester')
 async def asyncTearDown(self):await self.client.close();self.tmp.cleanup()
 async def post(self,body,status=200):
  r=await self.client.post('/admin/api',headers=self.h,json=body);d=await r.json();self.assertEqual(r.status,status,d);return d
 async def test_existing_image_visibility_and_order(self):
  await self.post({'action':'activity_config','id':'dial:luck','version':0,'enabled':True,'showIcon':False,'iconOrder':4,'iconImage':'135'})
  p=self.store.player(1);self.assertEqual(p['activity']['privateIcon']['dial:luck'],2);self.assertEqual(p['activity']['privateIconOrder']['dial:luck'],5);self.assertEqual(p['activity']['privateIconImage']['dial:luck'],'135');self.assertFalse(p['activity']['dial']['luckDesc'])
  response=await self.client.get('/assets/event-icon-sheet.png');self.assertEqual(response.status,200);self.assertTrue((await response.read()).startswith(b'\x89PNG'))
  await self.post({'action':'activity_config','id':'dial:luck','version':1,'enabled':True,'iconImage':'999'},400)
 async def test_pack_icon_and_shared_event_images(self):
  await self.post({'action':'pack_icon_config','version':0,'showIcon':False,'iconOrder':7,'iconImage':'135'})
  p=self.store.player(1);self.assertEqual(p['activity']['privateIcon']['packActivity'],2);self.assertEqual(p['activity']['privateIconOrder']['packActivity'],8);self.assertEqual(p['activity']['privateIconImage']['packActivity'],'135')
  r=await self.client.get('/admin/economy',headers=self.h);data=await r.json();self.assertEqual(data['packIcon']['iconImage'],'135')
  await self.post({'action':'pack_icon_config','version':0,'showIcon':True,'iconImage':'135'},409)
 async def test_recovered_client_filters_hidden_sign_in(self):
  await self.post({'action':'activity_config','id':'signIn','version':0,'enabled':True,'showIcon':False})
  p=self.store.player(1);fixture=Path(__file__).parent/'fixtures/client_profile.cjs'
  r=subprocess.run(['node',str(fixture)],input=json.dumps({'profile':p,'checkTeam':True,'checkEventIconClient':True}),text=True,capture_output=True)
  self.assertEqual(r.returncode,0,r.stderr);self.assertNotIn('signIn',json.loads(r.stdout)['iconClient'])
 async def test_custom_event_icon_settings(self):
  now=int(time.time());await self.post({'action':'event_save','id':'EVENT_ICON','name':'Test','start':now-1,'end':now+3600,'enabled':True,'showIcon':False,'iconOrder':2,'rewards':[{'entityId':119,'count':1}]})
  p=self.store.player(1);self.assertEqual(p['activity']['privateIcon']['EVENT_ICON'],2);self.assertEqual(p['activity']['privateIconOrder']['EVENT_ICON'],3)
 async def test_custom_lobby_visibility_tracks_schedule_and_setting(self):
  now=int(time.time());body={'action':'event_save','id':'EVENT_LOBBY','name':'Quà sảnh','start':now-1,'end':now+3600,'enabled':True,'showIcon':True,'showLobby':True,'iconOrder':2,'rewards':[{'entityId':119,'count':1}]}
  await self.post(body);p=self.store.player(1);self.assertEqual(p['activity']['privateLobbyEvents']['EVENT_LOBBY']['name'],'Quà sảnh')
  await self.post({**body,'version':1,'showLobby':False});self.assertNotIn('EVENT_LOBBY',self.store.player(1)['activity']['privateLobbyEvents'])
 async def test_disabled_seven_day_removed_and_restored(self):
  await self.post({'action':'activity_config','id':'privateLogin','version':0,'enabled':False})
  self.assertNotIn('privateLogin',self.store.player(1)['activity']['map'])
  await self.post({'action':'activity_config','id':'privateLogin','version':1,'enabled':True})
  self.assertIn('privateLogin',self.store.player(1)['activity']['map'])
 async def test_daily_offer_limit_rolls_over_and_can_change_cycle(self):
  now=int(time.time());body={'id':'daily','name':'Daily','enabled':True,'version':0,'limitPeriod':'daily','schedule':{'start':now-60,'end':now+172800,'repeat':'none','until':0},'rows':[{'currency':'gem','price':1,'limit':1,'enabled':True,'rewards':[{'entityId':119,'count':1}]}]}
  with self.store.transaction():offer_shops.save(self.store,body)
  ident=offer_shops.config(self.store)['shops'][0]['rows'][0]['id'];p=self.store.player(1);p['gem']=100;self.store.save(p)
  commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
  with self.assertRaises(ValueError):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
  with patch('time.time',return_value=now+86400):commerce.handle(self.store,1,'logic.playerHandler.buyGemGoods',{'id':ident,'costGem':1})
  saved=offer_shops.config(self.store)['shops'][0]
  with self.store.transaction():offer_shops.save(self.store,{**saved,'version':1,'limitPeriod':'event','schedule':body['schedule']})
  self.assertEqual(offer_shops.config(self.store)['shops'][0]['limitPeriod'],'event')

class EventIconClientTests(unittest.TestCase):
 def test_hidden_vip_gifts_and_lobby_button_opens_event(self):
  js=Path('tools/private_event_icons.js').read_text();code=r'''const vm=require('vm');let flags={upgradeVip:2,EV:1},player={activity:{privateIcon:flags,privateLobbyEvents:{EV:{name:'My event',image:'126'}}}};function Home(){}Home.prototype.update_=function(){};Home.prototype.onActivity_=function(id){this.opened=id};function Panel(){}Panel.genData=()=>({activitys:[]});Panel.prototype.update_=function(){};function Dial(){}Dial.genData=()=>null;Dial.types=[];Dial.prototype.update_=function(){};function Score(){}Score.genData=()=>null;Score.prototype.update_=function(){};let top={genVipItemData:()=>({giftRoleItem:{},giftItemItems:[1],giftStatus:2})},mods={serverMain:{player},activityPanel:Panel,homeScene:Home,dialPanel:Dial,scorePointPanel:Score,topUpPanel:top,buildExt:{},resource:{},helper:{}};let c={window:{__require:n=>mods[n]},cc:{Sprite:function(){},Button:function(){},Label:function(){},instantiate:()=>({getComponent:()=>({clickEvents:[1]}),getComponentInChildren:()=>({}),getChildByName:()=>null,on(name,fn){this.click=fn},setSiblingIndex(){},destroy(){this.destroyed=true}})},console};vm.runInNewContext(process.argv[1],c);c.window.DB2PrivateEventIcons.install();let v=top.genVipItemData();if(v.giftRoleItem||v.giftItemItems.length)throw Error('vip gift visible');let h=new Home();h.spActivityBt={parent:{},getSiblingIndex:()=>1};h.update_();h.__db2Lobby.EV.click();if(h.opened!=='EV')throw Error('wrong event');player.activity.privateLobbyEvents={};h.update_();if(h.__db2Lobby.EV)throw Error('stale icon');'''
  r=subprocess.run(['node','-e',code,js],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)
 def test_filter_sort_hide_and_dial_switch(self):
  js=Path('tools/private_event_icons.js').read_text();code=r'''const vm=require('vm');let flags={signIn:2,privateLogin:1,dream:2,'dial:luck':2,'dial:vip':1},orders={privateLogin:2,upgradeVip:1};let player={activity:{privateIcon:flags,privateIconOrder:orders,privateIconImage:{},dial:{luckDesc:'',vipDesc:'x'}},bag:{}};function Home(){}Home.prototype.update_=function(){};function Panel(){}Panel.genData=()=>({activitys:[{name:'signIn'},{name:'privateLogin'},{name:'upgradeVip'}]});Panel.prototype.update_=function(){};function Dial(){}Dial.types=['luck','vip'];Dial.genData=t=>player.activity.dial[t+'Desc']?{}:null;Dial.prototype.update_=function(t){this.actual=t};function Score(){}Score.genData=()=>null;Score.prototype.update_=function(){};let mods={serverMain:{player},homeScene:Home,activityPanel:Panel,dialPanel:Dial,scorePointPanel:Score,buildExt:{isPayDialNew:false},baseView:{removePanel(){}}};let c={window:{__require:n=>mods[n]},cc:{Sprite:function(){}},console};vm.runInNewContext(process.argv[1],c);c.window.DB2PrivateEventIcons.install();let a=Panel.genData().activitys.map(x=>x.name);if(a.join(',')!=='upgradeVip,privateLogin')throw Error(a);let dream={active:true},dial={active:true};let h=new Home();h.dreamBt=dream;h.dialBt=dial;h.update_();if(dream.active||!dial.active)throw Error('home icons');let d=new Dial();d.typeBts=[{},{}];d.update_('luck');if(d.actual!=='vip'||d.typeBts[0].active||!d.typeBts[1].active)throw Error('wheel');'''
  r=subprocess.run(['node','-e',code,js],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)

 def test_hidden_child_cannot_survive_in_shared_activity_group(self):
  js=Path('tools/private_event_icons.js').read_text();code=r"""const vm=require('vm');let player={activity:{privateIcon:{hidden:2,shown:1,packActivity:1}}};function Panel(){}Panel.genData=()=>({activitys:[{name:'packActivity',selectActivityName:'hidden',activityItems:[{name:'hidden'},{name:'shown'}]}]});Panel.prototype.update_=function(){};function Home(){}Home.prototype.update_=function(){};function Dial(){}Dial.genData=()=>null;Dial.types=[];Dial.prototype.update_=function(){};function Score(){}Score.genData=()=>null;Score.prototype.update_=function(){};let modules={serverMain:{player},activityPanel:Panel,homeScene:Home,dialPanel:Dial,scorePointPanel:Score};let c={window:{__require:n=>modules[n]},cc:{Sprite:function(){}},console};vm.runInNewContext(process.argv[1],c);c.window.DB2PrivateEventIcons.install();let data=Panel.genData();if(data.activitys[0].activityItems.length!==1||data.activitys[0].selectActivityName!=='shown')throw Error('hidden child remains');player.activity.privateIcon.shown=2;if(Panel.genData().activitys.length)throw Error('empty group remains');"""
  r=subprocess.run(['node','-e',code,js],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)

 def test_shop_button_hidden_when_all_shops_hidden(self):
  js=Path('tools/private_event_icons.js').read_text();code=r"""const vm=require('vm');let player={activity:{privateIcon:{packActivity:1,shopA:2},map:{shopA:{name:'shopA',resId:135}}}};function Home(){}Home.prototype.update_=function(){this.packActivityBt.active=true};function Panel(){}Panel.genData=()=>({activitys:[]});Panel.prototype.update_=function(){};function Dial(){}Dial.genData=()=>null;Dial.types=[];Dial.prototype.update_=function(){};function Score(){}Score.genData=()=>null;Score.prototype.update_=function(){};let mods={serverMain:{player},homeScene:Home,activityPanel:Panel,dialPanel:Dial,scorePointPanel:Score,buildExt:{}};let c={window:{__require:n=>mods[n]},cc:{Sprite:function(){}},console};vm.runInNewContext(process.argv[1],c);c.window.DB2PrivateEventIcons.install();let home=new Home();home.packActivityBt={active:true};home.update_();if(home.packActivityBt.active)throw Error('empty shop icon remains');player.activity.privateIcon.shopA=1;home.update_();if(!home.packActivityBt.active)throw Error('visible shop was hidden');"""
  r=subprocess.run(['node','-e',code,js],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)

 def test_client_uses_shipped_shop_icon_resource(self):
  js=Path('tools/private_event_icons.js').read_text();code=r"""const vm=require('vm');let image={spriteFrame:'original'},icon={getComponent:()=>image},button={data:{name:'custom'},getChildByName:()=>icon};let player={activity:{privateIcon:{custom:1},privateIconImage:{custom:'135'}}};function Panel(){}Panel.genData=()=>({activitys:[{name:'custom'}]});Panel.prototype.update_=function(){};function Home(){}Home.prototype.update_=function(){};function Dial(){}Dial.genData=()=>null;Dial.types=[];Dial.prototype.update_=function(){};function Score(){}Score.genData=()=>null;Score.prototype.update_=function(){};let mods={serverMain:{player},activityPanel:Panel,homeScene:Home,dialPanel:Dial,scorePointPanel:Score,resource:{activity_135_png:'activity/135'},helper:{setSpriteFrame(sprite,path){sprite.spriteFrame=path;}}};let c={window:{__require:n=>mods[n]},cc:{Sprite:function(){}},console};vm.runInNewContext(process.argv[1],c);c.window.DB2PrivateEventIcons.install();let p=new Panel();p.btItemMap={0:button};p.update_();if(image.spriteFrame!=='activity/135')throw Error('Wrong resource');player.activity.privateIconImage.custom='none';p.update_();if(image.spriteFrame!=='original')throw Error('Original icon not restored');"""
  r=subprocess.run(['node','-e',code,js],capture_output=True,text=True);self.assertEqual(r.returncode,0,r.stderr)
