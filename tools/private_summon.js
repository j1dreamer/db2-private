// Reuse the original new-hero reveal for newly obtained heroes on 100 draws.
(function(){
 window.DB2PrivateSummon={showNewHeroes:function(result,done){
  var roles=result&&result.team&&result.team.roles||{},seen={},queue=[];
  Object.keys(roles).forEach(function(key){var role=roles[key];if(!role||!role.kindId||seen[role.kindId])return;seen[role.kindId]=true;queue.push({kindId:role.kindId,star:role.star||3});});
  var finished=false;
  function next(){
   if(finished)return;
   if(!queue.length){finished=true;done();return;}
   var node,component;
   try{node=window.__require('baseView').addPointRoleEffectNode(queue.shift(),null,'point');component=node&&node.getComponent('pointRoleEffectNode');if(!component||typeof component.onYes_!=='function')throw Error('Missing original hero popup');}
   catch(error){finished=true;done();return;}
   var original=component.onYes_,used=false;
   component.onYes_=function(){if(used)return;used=true;component.onYes_=original;original.apply(component,arguments);next();};
  }
  next();
 },showHundredRewards:function(result){
  var base=window.__require('baseView'),map=result&&result._temp&&result._temp.entityCountMap||{},keys=Object.keys(map),offset=0;
  function showPage(){
   if(offset>=keys.length)return;
   var page={},end=Math.min(offset+10,keys.length);
   while(offset<end){var key=keys[offset++];page[key]=map[key];}
   base.addRewardEffectPanel(page,null,offset<keys.length?showPage:null);
  }
  this.showNewHeroes(result,showPage);
 }};
}());
