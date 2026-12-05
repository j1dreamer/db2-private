// Client-only auto-advance using the game's own Cocos buttons and scene flow.
(function(){
 var running=false,timer=null,last=null,waitStarted=0;
 function hint(text){try{window.__require('baseView').addHintPanel(text);}catch(ignored){}}
 function stop(reason){running=false;last=null;clearTimeout(timer);timer=null;if(reason)hint(reason);}
 function active(node){return !!node&&(!cc.isValid||cc.isValid(node))&&node.active!==false&&node.activeInHierarchy!==false;}
 function click(node){
  if(!active(node))return false;
  var button=node.getComponent(cc.Button);
  if(!button||button.interactable===false||button.enabledInHierarchy===false)return false;
  if(typeof button._onTouchBegan!=='function'||typeof button._onTouchEnded!=='function')return false;
  var event={target:node,currentTarget:node,stopPropagation:function(){},getLocation:function(){return node.convertToWorldSpaceAR?node.convertToWorldSpaceAR(cc.v2(0,0)):cc.v2(0,0);}};
  button._onTouchBegan(event);button._onTouchEnded(event);return true;
 }
 function tick(){
  if(!running)return;
  try{
   var manager=window.__require('sceneManager'),info=manager.getCurSceneInfo(),name=info&&info.name,target=null;
   if(name===manager.NAME.LOGIN_SCENE){stop('Auto đi ải đã dừng vì về màn đăng nhập.');return;}
   if(name===manager.NAME.BATTLE_SCENE){
    var battle=window.__require('battleScene').instance;
    if(battle&&active(battle.failPanel)){stop('Auto đi ải đã dừng vì trận thua.');return;}
    if(battle&&active(battle.winPanel)){
     var win=battle.winPanel.getComponent('battleWinPanel');
     if(win&&win.data&&win.data._opts&&win.data.battleType===window.__require('battle.consts').BATTLE_TYPE.SMAP){
      if(active(win.nextSmapBt))target=win.nextSmapBt;
      else if(Date.now()-waitStarted>6000){stop('Auto đi ải đã dừng: không có nút ải tiếp theo.');return;}
     }else if(win&&win.data){stop('Auto đi ải chỉ chạy trong ải có nút tiếp theo.');return;}
    }else waitStarted=Date.now();
   }else if(name===manager.NAME.SELECT_BATTLE_ROLES_SCENE){
    var selection=window.__require('selectBattleRolesScene').instance;
    if(selection&&selection.data&&selection.data.type===window.__require('selectBattleRolesScene').TYPE.SMAP_BATTLE_ATTACK_TEAM){
     if(selection.data.selectIdxs&&selection.data.selectIdxs.length)target=selection.battleBt;
     else if(Date.now()-waitStarted>6000){stop('Auto đi ải đã dừng: hãy chọn đội hình.');return;}
    }else if(selection&&selection.data){stop('Auto đi ải đã dừng ở chế độ khác.');return;}
   }else waitStarted=Date.now();
   if(target&&target!==last&&active(target)&&click(target)){last=target;waitStarted=Date.now();}
   else if(!target)last=null;
   if(target&&target===last&&Date.now()-waitStarted>15000){stop('Auto đi ải đã dừng: game chưa chuyển màn.');return;}
  }catch(error){stop('Auto đi ải đã dừng: '+(error.message||error));return;}
  timer=setTimeout(tick,800);
 }
 window.DB2PrivateNext={isRunning:function(){return running;},start:function(){if(running)return;running=true;last=null;waitStarted=Date.now();hint('Đã bật auto bấm ải tiếp theo trong game.');tick();},stop:stop,toggle:function(){if(running)stop('Đã dừng auto đi ải.');else this.start();}};
 if(cc.game&&cc.game.on&&cc.game.EVENT_HIDE)cc.game.on(cc.game.EVENT_HIDE,function(){if(running)stop('Auto đi ải đã dừng khi rời game.');});
}());
