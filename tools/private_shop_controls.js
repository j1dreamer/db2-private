// Receipt display and bag ordering for private in-game purchases.
(function(){
 function install(){
  var R=window.__require;if(!R)return;
  try{
   var bag=R('bagScene');
   if(bag&&!bag.__db2TicketOrder){var generate=bag.genData;bag.genData=function(){var data=generate.apply(this,arguments);if(!data||!data.itemItems)return data;data.itemItems=data.itemItems.map(function(item,index){return {item:item,index:index};}).sort(function(a,b){var av=Number(a.item.kindId),bv=Number(b.item.kindId),ap=av===1||av===2?0:1,bp=bv===1||bv===2?0:1;return ap-bp||a.index-b.index;}).map(function(row,i){row.item.idx=i;return row.item;});return data;};bag.__db2TicketOrder=true;}
   function refreshShop(){try{var home=R('homeScene').instance,node=home&&home.activityPanel;if(!node||!node.active)return;var panel=node.getComponent('activityPanel'),selected=panel.selectBt&&panel.selectBt.data;panel.update_(selected&&selected.name);}catch(err){console.error('DB2 shop refresh:',err);}}
   var handler=R('playerHandler');
   if(handler&&!handler.__db2GemRefresh){var buy=handler.buyGemGoods;handler.buyGemGoods=function(id,cost,callback){return buy.call(this,id,cost,function(result){if(callback)callback(result);if(result&&result.code===200)refreshShop();});};handler.__db2GemRefresh=true;}
   var Confirm=R('pointBuyConfirmPanel');
   if(Confirm&&!Confirm.__db2Receipt){Confirm.prototype.onPointBuy_=function(){var data=this.data,view=R('baseView');if(data.needPoint>data.topUpPoint){view.addHintPanel(R('i18n').t('点券不足'));return;}var self=this,method=data.isUseMoneyTicket2?'costTopUpPoint2':'costTopUpPoint';view.addLoading();handler[method](data.goodsId,function(result){self.onClose_();if(result&&result._temp&&result._temp.entityCountMap)view.addRewardEffectPanel(result._temp.entityCountMap);refreshShop();});};Confirm.__db2Receipt=true;}
   var E=R('buildExt');E.scorePointShowHundredBt=true;E.newServerHideAdvancedLuckClassIds=[];
   var point=R('pointScene');
   if(point&&!point.__db2PoolPreview){
    var oldPools=point.genSwitchAdvancedPoolPanelData;
    point.genSwitchAdvancedPoolPanelData=function(){
     var player=R('serverMain').player,pools=player&&player.extra&&player.extra.privateGachaPools;
     if(!pools)return oldPools.apply(this,arguments);
     var byIndex={},role=R('roleItem'),data=R('dataApi'),wish=player.point.advancedSpecialInfo;
     [202,203,204].forEach(function(id,index){
      var seen={},ids=(pools[String(id)]||[]).slice();
      if(wish&&wish.classIds)wish.classIds.forEach(function(cls){var soul=data.findSoulByClassId(cls);if(soul)ids.unshift(soul.roleId);});
      byIndex[index]=ids.filter(function(kind){if(seen[kind])return false;seen[kind]=true;return true;}).map(function(kind){return role.genData({kindId:kind,star:3});});
     });
     return {selectAdvancedIdx:player.point.selectAdvancedIdx,roleItemsMap:byIndex};
    };
    function showPool(scene,id,old,args){
     var player=R('serverMain').player,pools=player&&player.extra&&player.extra.privateGachaPools;
     if(!pools||!pools[String(id)])return old.apply(scene,args);
     var data=R('dataApi'),view=R('baseView'),res=R('resource'),wish=player.point.advancedSpecialInfo,classes=[],seen={};
     pools[String(id)].forEach(function(kind){var hero=data.role.findById(kind);if(hero&&!seen[hero.classId]){seen[hero.classId]=true;classes.push(hero.classId);}});
     if(id!==102&&wish&&wish.classIds)wish.classIds.forEach(function(cls){if(!seen[cls]){seen[cls]=true;classes.push(cls);}});
     classes.sort(function(a,b){return data.role.findOneBy('classId',b).group-data.role.findOneBy('classId',a).group;});
     view.addPanel(scene.advancedViewPanel);scene.advancedViewRoleSp.active=false;
     var infos=R('canUseRolesPanel').genData(classes).roleInfos;
     scene.advancedViewPanel.roleSpMap=scene.advancedViewPanel.roleSpMap||{};view.preHideNodeMap(scene.advancedViewPanel.roleSpMap);
     Object.keys(infos).forEach(function(key){var node=scene.advancedViewPanel.roleSpMap[key];if(!node){node=cc.instantiate(scene.advancedViewRoleSp);node.parent=scene.advancedViewRoleSpsLayout;scene.advancedViewPanel.roleSpMap[key]=node;}node.active=true;view.markHideNode(node);node.idx=key;var info=infos[key];node.data=info;node.getChildByName('name_label').getComponent(cc.Label).string=info.name;view.setSpriteFrame(node.getChildByName('above_sp').getComponent(cc.Sprite),res['friendship_'+info.classId+'_png']);view.setSpriteFrame(node.getChildByName('group_sp').getComponent(cc.Sprite),res['misc_role_big_group_'+info.group+'_png'],true,true);});
     view.hideNodeMap(scene.advancedViewPanel.roleSpMap);
    }
    var normalView=point.prototype.onNormalView_,advancedView=point.prototype.onAdvancedView_;
    point.prototype.onNormalView_=function(){return showPool(this,102,normalView,arguments);};
    point.prototype.onAdvancedView_=function(){return showPool(this,[202,203,204][this.data._point.selectAdvancedIdx],advancedView,arguments);};
    var oldTick=point.prototype.tick_;
    point.prototype.tick_=function(){
     var result=oldTick.apply(this,arguments),player=R('serverMain').player,configs=player&&player.extra&&player.extra.privateGachaRotation;
     if(configs){var helper=R('helper'),moment=R('moment'),now=Date._now?Date._now():Date.now();
      function apply(label,id){var cfg=configs[String(id)];if(!label||!cfg||!cfg.enabled)return;if(!cfg.nextAt){label.string='Đã kết thúc';return;}var duration=moment.duration(Math.max(0,cfg.nextAt*1000-now));label.string=helper.formatDuration(duration.asHours(),duration.minutes(),duration.seconds());}
      apply(this.switchTimeLabel,102);apply(this.switchAdvancedTimeLabel,[202,203,204][player.point.selectAdvancedIdx]);
     }return result;
    };
    point.__db2PoolPreview=true;
   }
  }catch(err){console.error('DB2 shop controls:',err);}
 }
 window.DB2PrivateShopControls={install:install};
}());
