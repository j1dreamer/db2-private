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
   var E=R('buildExt');E.scorePointShowHundredBt=true;
  }catch(err){console.error('DB2 shop controls:',err);}
 }
 window.DB2PrivateShopControls={install:install};
}());
