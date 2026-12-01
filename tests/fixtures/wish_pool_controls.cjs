const fs=require('fs'),vm=require('vm'),assert=require('assert');
function Point(){} Point.genSwitchAdvancedPoolPanelData=()=>({old:true});Point.prototype.onNormalView_=()=>{};Point.prototype.onAdvancedView_=()=>{};Point.prototype.tick_=()=>{};function Confirm(){}
const player={extra:{privateGachaRotation:{202:{enabled:true,nextAt:Math.floor(Date.now()/1000)+3600}},privateGachaPools:{102:[11],202:[11,22],203:[22],204:[]}},point:{selectAdvancedIdx:0,advancedSpecialInfo:{classIds:[2]}}};const roles={11:{classId:1,group:4},22:{classId:2,group:4}};
const view={addPanel(){},preHideNodeMap(){},markHideNode(){},hideNodeMap(){},setSpriteFrame(){}};
const mods={bagScene:{genData(){return {itemItems:[]}}},playerHandler:{buyGemGoods(){}},pointBuyConfirmPanel:Confirm,buildExt:{},pointScene:Point,serverMain:{player},roleItem:{genData(x){return x}},dataApi:{findSoulByClassId(){return {roleId:22}},role:{findById(id){return roles[id]},findOneBy(k,id){return Object.values(roles).find(x=>x.classId===id)}}},baseView:view,helper:{formatDuration(h,m,s){return [h,m,s].join(':')}},moment:{duration(ms){return {asHours(){return Math.floor(ms/3600000)},minutes(){return Math.floor(ms/60000)%60},seconds(){return Math.floor(ms/1000)%60}}}},resource:{},canUseRolesPanel:{genData(ids){return {roleInfos:ids.map(id=>({name:'N',classId:id,group:4}))}}}};
const ctx={window:{__require:k=>mods[k]},console,cc:{Label:function(){},Sprite:function(){},instantiate(){return {getChildByName(){return {getComponent(){return {}}}}}}}};
vm.runInNewContext(fs.readFileSync('tools/private_shop_controls.js','utf8'),ctx);ctx.window.DB2PrivateShopControls.install();
const pools=Point.genSwitchAdvancedPoolPanelData();assert.equal(pools.roleItemsMap[0].length,2);assert.equal(pools.roleItemsMap[1].length,1);
const scene=new Point();Object.assign(scene,{data:{_point:{selectAdvancedIdx:0}},advancedViewPanel:{},advancedViewRoleSp:{},advancedViewRoleSpsLayout:{}});
scene.onNormalView_();assert.equal(Object.keys(scene.advancedViewPanel.roleSpMap).length,1);scene.onAdvancedView_();assert.equal(Object.keys(scene.advancedViewPanel.roleSpMap).length,2);

scene.switchTimeLabel={};scene.switchAdvancedTimeLabel={};scene.tick_();assert.ok(scene.switchAdvancedTimeLabel.string);player.extra.privateGachaRotation[202].nextAt=null;scene.tick_();assert.equal(scene.switchAdvancedTimeLabel.string,'Đã kết thúc');
