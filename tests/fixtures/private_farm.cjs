const fs=require('fs'),vm=require('vm'),assert=require('assert');
const sent=[],events=[];let confirmation,opts,serverFloor=1617;
class Setting{update_(){this.centerBt.active=false;}onCenter_(){events.push('old-center');}}
class Select{onYes_(){events.push('old-yes');}}
const label={string:'ID Center'},classes={settingPanel:Setting,selectBattleRolesScene:Select};
const modules={serverMain:{token:'session',url:'https://example.test',player:{endless:{topPassId:1617}}},sdkApi:{logoutCallBack:()=>events.push('logout')},baseView:{addHintPanel:msg=>events.push(msg),addMessageBox:(msg,cb)=>{events.push(msg);confirmation=cb;}},sceneManager:{NAME:{SELECT_BATTLE_ROLES_SCENE:'select'},pushScene:(scene,data)=>{events.push(scene);opts=data.opts;}},selectBattleRolesScene:{TYPE:{ARENA_DEFENSE_TEAM:3}}};
const window={DB2PrivateI18n:{t:k=>k},DB2PrivateUI:{canvas:()=>null},__require:n=>modules[n]};
class XHR{open(method,url){this.url=url;}setRequestHeader(){}send(body){const data=JSON.parse(body);sent.push(data);events.push(data.action);this.status=200;this.readyState=4;this.responseText=JSON.stringify({ok:true,run:data.action==='arenaTeam'?{team:['1','3'],ships:['7'],floor:serverFloor}:{status:'running'}});this.onreadystatechange();}}
const cc={js:{getClassByName:n=>classes[n]},Label:function(){}};
vm.runInNewContext(fs.readFileSync('tools/private_farm.js','utf8'),{window,XMLHttpRequest:XHR,cc,Object,Array,Number});
window.DB2PrivateFarm.mountLobby();let s=new Setting();s.centerBt={getComponentsInChildren:()=>[label]};s.update_();assert(s.centerBt.active);assert.equal(label.string,'Tự động');s.onCenter_();assert.equal(opts.expectedFloor,1617);assert(!events.includes('logout'));
let view=new Select();view.statusData={opts};view.data={selectIdxs:['3'],selectShipIdxs:['7']};view.onYes_();assert(events.some(x=>typeof x==='string'&&x.includes('ải 1618')));assert(!events.includes('logout'));confirmation();assert(events.indexOf('logout')<events.indexOf('startOffline'));assert.equal(sent.at(-1).expectedFloor,1617);assert.deepEqual(JSON.parse(JSON.stringify(sent.at(-1).team)),['3']);
serverFloor=0;confirmation=null;window.DB2PrivateFarm.open();assert.equal(confirmation,null);assert(events.some(x=>typeof x==='string'&&x.includes('không khớp')));
console.log('Native settings and formation select Xà Đạo, validate floor and require logout confirmation');
