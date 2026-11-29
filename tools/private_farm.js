// Account-scoped server automation. Never synthesizes taps or executes downloaded code.
(function(){
 var U=window.DB2PrivateUI,T=window.DB2PrivateI18n,api=window.DB2PrivateFarm={};
 function request(action,extra,done){
  try{
   var main=window.__require('serverMain'),xhr=new XMLHttpRequest(),payload=Object.assign({token:main.token,action:action},extra||{}),ended=false;
   function finish(error,data){if(ended)return;ended=true;done(error,data);}
   xhr.open('POST',main.url+'/user/autoAdventure',true);xhr.setRequestHeader('Content-Type','application/json');xhr.timeout=10000;
   xhr.onreadystatechange=function(){if(xhr.readyState!==4)return;var value;try{value=JSON.parse(xhr.responseText);}catch(ignored){}finish(xhr.status===200&&value&&value.ok?null:(value&&value.error||T.t('farm.error')),value&&value.run);};
   xhr.onerror=xhr.ontimeout=function(){finish(T.t('farm.error'));};xhr.send(JSON.stringify(payload));
  }catch(error){done(error.message||T.t('farm.error'));}
 }
 api.open=function(){
  if(window.DB2PrivateAuto)window.DB2PrivateAuto.beforeModal();
  var m=U.modal('DB2PrivateControls',T.t('farm.title'),560,360);if(!m)return;
  var b=m.box,formation;try{formation=window.__require('selectBattleRolesScene').instance;}catch(ignored){}
  var selected=formation&&formation.data&&formation.data.selectIdxs,ships=formation&&formation.data&&formation.data.selectShipIdxs;
  var team=Array.isArray(selected)?selected.slice():[],companions=Array.isArray(ships)?ships.slice():[];
  U.text(b,T.t('farm.instructions'),16,0,112,500,38);
  U.text(b,T.t('farm.team',[team.length,companions.length]),16,0,75,500,34);
  U.text(b,T.t('farm.threshold'),15,-100,33,260,34);
  var limit=U.edit(b,'3',90,146,33,false),status=U.text(b,'',15,0,-28,500,70);
  function show(error,run){if(!cc.isValid(b))return;if(error){status.string=String(error);return;}run=run||{};status.string=T.t('farm.state',[T.t('farm.status.'+(run.stopRequested&&run.status==='running'?'stopping':run.status||'idle')),run.floor||0,run.wins||0,run.losses||0,run.lossLimit||3])+(run.reason?'\n'+run.reason:'');}
  function start(mode){if(!team.length){show(T.t('farm.selection'));return;}request('start',{mode:mode,team:team,ships:companions,lossLimit:Number(limit.string)},show);}
  U.button(b,T.t('farm.endless'),164,-177,-105,function(){start('endless');});
  U.button(b,T.t('farm.expedition'),164,0,-105,function(){start('expedition');});
  U.button(b,T.t('farm.stop'),164,177,-105,function(){request('stop',{},show);},true);
  U.button(b,T.t('farm.refresh'),200,0,-157,function(){request('status',{},show);},true);
  request('status',{},show);
 };
}());
