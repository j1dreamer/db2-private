// Offline Snake Way automation uses the game's own formation and confirmation UI.
(function(){
 var U=window.DB2PrivateUI,T=window.DB2PrivateI18n,api=window.DB2PrivateFarm={};
 function request(action,extra,done,session){
  try{var main=session||window.__require('serverMain'),xhr=new XMLHttpRequest(),payload=Object.assign({token:main.token,action:action},extra||{}),ended=false;
   function finish(error,data){if(ended)return;ended=true;done(error,data);}
   xhr.open('POST',main.url+'/user/autoAdventure',true);xhr.setRequestHeader('Content-Type','application/json');xhr.timeout=10000;
   xhr.onreadystatechange=function(){if(xhr.readyState!==4)return;var value;try{value=JSON.parse(xhr.responseText);}catch(ignored){}finish(xhr.status===200&&value&&value.ok?null:(value&&value.error||T.t('farm.error')),value&&value.run);};
   xhr.onerror=xhr.ontimeout=function(){finish(T.t('farm.error'));};xhr.send(JSON.stringify(payload));
  }catch(error){done(error.message||T.t('farm.error'));}
 }
 function hint(message){try{window.__require('baseView').addHintPanel(message);}catch(ignored){}}
 function clientFloor(){var p=window.__require('serverMain').player;return p&&p.endless?p.endless.topPassId:null;}
 api.open=function(){
  request('arenaTeam',{},function(error,data){
   if(error){hint(String(error));return;}
   if(typeof clientFloor()!=='number'||clientFloor()!==data.floor){hint('Tiến độ Xà Đạo không khớp server. Hãy đăng nhập lại để đồng bộ.');return;}
   try{var R=window.__require,manager=R('sceneManager'),selector=R('selectBattleRolesScene');hookClasses();
    var klass=cc.js.getClassByName('selectBattleRolesScene');if(!klass||!klass.prototype._db2AutoFormation)throw new Error('Chưa sẵn sàng chọn đội hình');
    manager.pushScene(manager.NAME.SELECT_BATTLE_ROLES_SCENE,{type:selector.TYPE.ARENA_DEFENSE_TEAM,opts:{privateOffline:true,expectedFloor:data.floor,selectIdxs:data.team||[],selectShipIdxs:data.ships||[]}});
   }catch(e){hint('Không mở được đội hình: '+e.message);}
  });
 };
 function confirmSelection(view){
  var team=(view.data.selectIdxs||[]).slice(),ships=(view.data.selectShipIdxs||[]).slice(),floor=view.statusData.opts.expectedFloor;
  if(!team.length){hint('Hãy chọn ít nhất một chiến binh.');return;}
  request('arenaTeam',{},function(error,data){
   if(error){hint(String(error));return;}
   if(data.floor!==floor||clientFloor()!==floor){hint('Tiến độ Xà Đạo đã thay đổi. Hãy đăng nhập lại để đồng bộ.');return;}
   var R=window.__require;
   R('baseView').addMessageBox('Tự động Xà Đạo từ ải '+(floor+1)+' đến tối đa ải 5000. Xác nhận sẽ đăng xuất; đăng nhập lại sẽ dừng. Tiếp tục?',function(){
    var main=R('serverMain'),session={token:main.token,url:main.url};
    try{R('sdkApi').logoutCallBack();}catch(e){hint('Không thể đăng xuất: '+e.message);return;}
    request('startOffline',{confirmed:true,team:team,ships:ships,lossLimit:3,expectedFloor:floor},function(err){hint(err?'Chưa thể tự động Xà Đạo: '+err:'Đã bật tự động Xà Đạo.');},session);
   });
  });
 }
 function hookClasses(){
  try{var setting=cc.js.getClassByName('settingPanel');if(setting&&!setting.prototype._db2AutoSetting){
   var update=setting.prototype.update_;setting.prototype.update_=function(){var result=update.apply(this,arguments);if(this.centerBt){this.centerBt.active=true;var labels=this.centerBt.getComponentsInChildren(cc.Label);if(labels.length){labels[0].string='Tự động';if(window.DB2PrivateFonts)window.DB2PrivateFonts.custom(labels[0]);}}return result;};
   setting.prototype.onCenter_=function(){api.open();};setting.prototype._db2AutoSetting=true;
  }}catch(e){console.error('DB2 settings auto:',e);}
  try{var selection=cc.js.getClassByName('selectBattleRolesScene');if(selection&&!selection.prototype._db2AutoFormation){
   var yes=selection.prototype.onYes_;selection.prototype.onYes_=function(){if(this.statusData&&this.statusData.opts&&this.statusData.opts.privateOffline){confirmSelection(this);return;}return yes.apply(this,arguments);};selection.prototype._db2AutoFormation=true;
  }}catch(e){console.error('DB2 formation auto:',e);}
 }
 api.mountLobby=function(){try{hookClasses();var c=U.canvas();if(c){var old=c.getChildByName('DB2PrivateArenaAuto');if(old)U.destroy(old);}}catch(e){console.error('DB2 auto:',e);}};
 api.openArena=api.open;
 if(cc.director&&cc.director.on)cc.director.on(cc.Director.EVENT_AFTER_SCENE_LAUNCH,function(){setTimeout(api.mountLobby,0);});
}());
