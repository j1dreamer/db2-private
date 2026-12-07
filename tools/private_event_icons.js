// Declarative event icon visibility, order and optional PNG images.
(function(){
 function state(){var R=window.__require,p=R&&R('serverMain').player,a=p&&p.activity||{};return {visible:a.privateIcon||{},order:a.privateIconOrder||{},image:a.privateIconImage||{}};}
 function canonical(name){return /^buyCard_/.test(name||'')?'buyCard7day':name;}
 function visible(s,name){return s.visible[canonical(name)]!==2;}
 function order(s,name){return s.order[canonical(name)]||101;}
 function applyImage(node,id){
  if(!node||!node.getComponent)return;var sprite=node.getComponent(cc.Sprite);if(!sprite)return;
  if(!node.__db2OriginalFrame)node.__db2OriginalFrame=sprite.spriteFrame;
  if(!id||id==='none'){if(node.__db2Applied){sprite.spriteFrame=node.__db2OriginalFrame;node.__db2Applied=false;}return;}
  if(!/^(10[1-9]|11[0-3]|12[1-9]|13[0-6])$/.test(String(id)))return;
  var R=window.__require,res=R('resource')['activity_'+id+'_png'];if(!res)return;
  var helper=R('helper');if(helper&&typeof helper.setSpriteFrame==='function')helper.setSpriteFrame(sprite,res,false,true);else sprite.spriteFrame=res;node.__db2Applied=true;
 }
 function install(){
  var R=window.__require;if(!R)return;
  try{
   var Activity=R('activityPanel');
   if(Activity&&!Activity.__db2Icons){
    var gen=Activity.genData;Activity.genData=function(){
     var value=gen.apply(this,arguments),s=state();if(!value||!value.activitys)return value;
     value.activitys=value.activitys.filter(function(item){return visible(s,item.name);}).map(function(item){
      if(!Array.isArray(item.activityItems))return item;
      item.activityItems=item.activityItems.filter(function(child){return visible(s,child.name);});
      if(item.activityItems.length&&!item.activityItems.some(function(child){return child.name===item.selectActivityName;}))item.selectActivityName=item.activityItems[0].name;
      return item;
     }).filter(function(item){return !Array.isArray(item.activityItems)||item.activityItems.length>0;});
     value.activitys=value.activitys.map(function(item,i){return {item:item,i:i};}).sort(function(a,b){return order(s,a.item.name)-order(s,b.item.name)||a.i-b.i;}).map(function(v){return v.item;});
     return value;
    };
    var panel=Activity.prototype,update=panel.update_;
    panel.update_=function(){var result=update.apply(this,arguments),s=state(),items=this.btItemMap||{};Object.keys(items).forEach(function(k){var node=items[k],icon=node&&node.getChildByName&&node.getChildByName('icon_sp');if(node&&node.data)applyImage(icon,s.image[canonical(node.data.name)]);});return result;};
    Activity.__db2Icons=true;
   }
   var Score=R('scorePointPanel');
   if(Score&&!Score.__db2Icons){
    var scoreGen=Score.genData;Score.genData=function(){var value=scoreGen.apply(this,arguments),s=state();if(!value)return value;var filtered={};Object.keys(value.scorePointInfoMap||{}).forEach(function(k){if(visible(s,k))filtered[k]=value.scorePointInfoMap[k];});if(!Object.keys(filtered).length)return null;value.scorePointInfoMap=filtered;return value;};
    var scoreUpdate=Score.prototype.update_;Score.prototype.update_=function(){var data=Score.genData();if(!data){if(this.node)R('baseView').removePanel(this.node);return;}if(this.selectPointInfo&&!data.scorePointInfoMap[this.selectPointInfo.activityName])this.selectPointInfo=null;var result=scoreUpdate.apply(this,arguments),s=state(),parent=this.leftBtsContent;if(parent&&parent.getChildByName){var nodes=[1,2,3].map(function(i){return {node:parent.getChildByName('point_'+i+'_bt'),name:'scorePoint'+i};}).filter(function(x){return x.node&&x.node.getSiblingIndex&&x.node.setSiblingIndex;});var slots=nodes.map(function(x){return x.node.getSiblingIndex();}).sort(function(a,b){return a-b;});nodes.sort(function(a,b){return order(s,a.name)-order(s,b.name)||a.node.getSiblingIndex()-b.node.getSiblingIndex();});nodes.forEach(function(x,i){x.node.setSiblingIndex(slots[i]);});}return result;};Score.__db2Icons=true;
   }
   var Dial=R('dialPanel');
   if(Dial&&!Dial.__db2Icons){
    var dialUpdate=Dial.prototype.update_;
    Dial.prototype.update_=function(type){
     var types=Dial.types||[],available=types.filter(function(t){return !!Dial.genData(t);});
     if(!available.length){if(this.node)R('baseView').removePanel(this.node);return;}
     if(available.indexOf(type)<0)type=available[0];
     (this.typeBts||[]).forEach(function(button,i){if(button)button.active=available.indexOf(types[i])>=0;});
     return dialUpdate.call(this,type);
    };Dial.__db2Icons=true;
   }
   var Home=R('homeScene');
   if(Home&&!Home.__db2Icons){
    var original=Home.prototype.update_;
    Home.prototype.update_=function(){
     var result=original.apply(this,arguments),s=state(),activity=R('serverMain').player.activity||{},dial=activity.dial||{};
     var specs=[{node:this.packActivityBt,ids:['packActivity']},{node:this.dreamBt,ids:['dream']},{node:this.spActivityBt,ids:['privateSpWish']},{node:this.taskActiveBt,ids:['task_active']},{node:this.scorePointBt,ids:['scorePoint1','scorePoint2','scorePoint3']},{node:this.dialBt,ids:['dial:luck','dial:vip','dial:svip','dial:shen'].concat(R('buildExt').isPayDialNew?[]:['dial:pay'])},{node:this.dial2Bt,ids:['dial:pay']}];
     specs.forEach(function(spec){var node=spec.node;if(!node)return;var active=spec.ids.filter(function(name){return visible(s,name);});if(spec.node===this.dialBt)active=active.filter(function(name){return !!dial[name.slice(5)+'Desc'];});if(spec.node===this.dial2Bt&&!dial.payDesc)active=[];if(!active.length)node.active=false;active.sort(function(a,b){return order(s,a)-order(s,b);});spec.chosen=active[0];spec.rank=order(s,spec.chosen);var imageNode=node.getChildByName&&(node.getChildByName('icon_sp')||(spec.node===this.spActivityBt&&node.getChildByName('role_sp')));if(!imageNode&&node.getComponent&&node.getComponent(cc.Sprite))imageNode=node;applyImage(imageNode,s.image[spec.chosen]);},this);
     if(this.packActivityBt&&this.packActivityBt.active){var now=Date.now(),map=activity.map||{};var hasVisibleShop=Object.keys(map).some(function(key){var item=map[key],start=item&&item.start_time,end=item&&item.end_time;return item&&Number(item.resId)===135&&visible(s,item.name||key)&&(start==null||start<0||start<=now)&&(end==null||end<0||end>now);});if(!hasVisibleShop)this.packActivityBt.active=false;}
     var lobby=activity.privateLobbyEvents||{},home=this,template=this.spActivityBt;
     this.__db2Lobby=this.__db2Lobby||{};
     Object.keys(this.__db2Lobby).forEach(function(id){if(!lobby[id]||!visible(s,id)){var old=home.__db2Lobby[id];if(old&&old.destroy)old.destroy();delete home.__db2Lobby[id];}});
     if(template&&template.parent&&cc.instantiate&&cc.Button)Object.keys(lobby).forEach(function(id){
      if(!visible(s,id))return;var data=lobby[id],node=home.__db2Lobby[id];
      if(!node){node=cc.instantiate(template);node.name='db2_custom_'+id;node.parent=template.parent;var button=node.getComponent(cc.Button);if(button)button.clickEvents=[];if(node.on)node.on('click',function(){if(visible(state(),id)&&home.onActivity_)home.onActivity_(id);});home.__db2Lobby[id]=node;}
      node.active=true;var label=node.getComponentInChildren&&node.getComponentInChildren(cc.Label);if(label)label.string=data.name||id;
      var img=node.getChildByName&&(node.getChildByName('icon_sp')||node.getChildByName('role_sp'));applyImage(img,data.image||'126');
      specs.push({node:node,rank:Number(data.order)||101});
     });
     var groups=[];specs.forEach(function(spec){if(!spec.node||!spec.node.parent||!spec.node.getSiblingIndex||!spec.node.setSiblingIndex)return;var g=groups.find(function(x){return x.parent===spec.node.parent;});if(!g){g={parent:spec.node.parent,items:[]};groups.push(g);}g.items.push(spec);});
     groups.forEach(function(g){var slots=g.items.map(function(x){return x.node.getSiblingIndex();}).sort(function(a,b){return a-b;});g.items.sort(function(a,b){return a.rank-b.rank||a.node.getSiblingIndex()-b.node.getSiblingIndex();});g.items.forEach(function(x,i){x.node.setSiblingIndex(slots[i]);});});
     return result;
    };Home.__db2Icons=true;
   }
   var TopUp=R('topUpPanel');
   if(TopUp&&TopUp.genVipItemData&&!TopUp.__db2Icons){var vipGen=TopUp.genVipItemData;TopUp.genVipItemData=function(){var data=vipGen.apply(this,arguments);if(data&&!visible(state(),'upgradeVip')){data.giftRoleDrop=null;data.giftRoleItem=null;data.giftItemItems=[];data.giftStatus=null;}return data;};TopUp.__db2Icons=true;}
  }catch(err){console.error('DB2 event icons:',err);}
 }
 window.DB2PrivateEventIcons={install:install};
}());
