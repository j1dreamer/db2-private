// Real recovered combat engine. Rendering is replaced by an event sink only.
const fs=require('fs'),vm=require('vm'),crypto=require('crypto'),path=require('path');
const input=JSON.parse(fs.readFileSync(0,'utf8'));const events=[];
const cache={'cryptoApi':{},'buildExt':{},'async':{},'resource':{},'battleScene':{instance:null},'i18n':{t:x=>x,a:x=>x},'md5':s=>crypto.createHash('md5').update(s).digest('hex'),'data':{},
 'battle.msgHandler':{emit:(name,data)=>{if(name==='onOver')events.push(data);}}};
for(const file of fs.readdirSync(path.join(__dirname,'../tables')).filter(x=>x.endsWith('Data.json'))){cache.data[file.slice(0,-9)]=JSON.parse(fs.readFileSync(path.join(__dirname,'../tables',file),'utf8'));}
// Generate stage data for the same private extension as the native client.
(function(){const rows=cache.data.smap,cols=rows[0],id=cols.indexOf('kindId'),no=cols.indexOf('no'),bmap=cols.indexOf('bmapId'),coin=cols.indexOf('coin'),z1=cols.indexOf('mobZone1'),z2=cols.indexOf('mobZone2'),show=cols.indexOf('showMobIds'),boss=cols.indexOf('showBossId'),base=rows.slice(1).find(r=>r[bmap]===401&&r[no]===3700);if(!base)throw Error('Missing endless template');for(let n=3701;n<=5000;n++){const row=base.slice(),mob=(z)=>base[z===1?z1:z2].map((_,i)=>90000000+n*100+z*10+i+1);row[id]=40000+n;row[no]=n;row[coin]=371900+100*(n-3700);row[z1]=mob(1);row[z2]=mob(2);row[show]=row[z2].slice();row[boss]=row[z2].at(-1);rows.push(row);}const n=Number(input.smapId)-40000;if(n<3701||n>5000)return;const mobs=cache.data.mob,mc=mobs[0],mi=mc.indexOf('kindId'),byId=new Map(mobs.slice(1).map(r=>[r[mi],r])),factor=1000+2*(n-3700)+(n%10===0?500:0);for(let z=1;z<=2;z++){const original=base[z===1?z1:z2];for(let i=0;i<original.length;i++){const src=byId.get(original[i]);if(!src)throw Error('Missing mob template');const row=src.slice();row[mi]=90000000+n*100+z*10+i+1;for(const key of ['hp','atk','def','mdef']){const j=mc.indexOf(key);row[j]=Math.floor(row[j]*factor/1000);}mobs.push(row);}}})();
const context={cc:{macro:{},_RF:{push(){},pop(){}}},console:{log(){},warn(){}},Date,Math,Uint8Array,
 _setTimeout(){throw Error('Unexpected renderer timer');},_clearTimeout(){},_clearInterval(){}};
const records={};
function load(name){
 if(name in records)return records[name].exports;
 if(name in cache)return cache[name];
 let source=fs.readFileSync(path.join(__dirname,'battle_modules',name+'.js'),'utf8');
 if(name==='battle.timer'&&['expedition','timePeak'].includes(input.mode)){
  const old='[ n.BATTLE_TYPE.SMAP, n.BATTLE_TYPE.TAIL, n.BATTLE_TYPE.BOSS, n.BATTLE_TYPE.GUILD_BOSS ]';
  if(source.split(old).length!==3)throw Error('Unexpected expedition record boundary');
  source=source.split(old).join('[ n.BATTLE_TYPE.SMAP, n.BATTLE_TYPE.TAIL, n.BATTLE_TYPE.BOSS, n.BATTLE_TYPE.GUILD_BOSS, n.BATTLE_TYPE.'+(input.mode==='timePeak'?'TIME_PEAK':'EXPEDITION')+' ]');
 }
 const begin=source.indexOf('function('),end=source.lastIndexOf('}, {');
 if(end<0)throw Error('Bad recovered module: '+name);
 const mod={exports:{}};records[name]=mod;
 vm.runInNewContext('('+source.slice(begin,end)+'})',context,{filename:name+'.js'})(load,mod,mod.exports);
 return cache[name]=mod.exports;
}
load('dataApi').init();
// Source-verified ENG startup rules are shared with native clients.
const longRules=JSON.parse(fs.readFileSync(path.join(__dirname,'../tables/clientRules.json'),'utf8'));
Object.assign(cache.buildExt,longRules.flags);
for(const [key,value]of Object.entries(longRules.config)){
 const parts=key.split('.');let target=load('serverConfig');
 for(const part of parts.slice(0,-1))target=target[part];
 target[parts.at(-1)]=JSON.parse(JSON.stringify(value));
}
if(input.mode==='constants'){process.stdout.write(JSON.stringify({server:load('serverConfig'),client:load('clientConfig'),battle:load('battle.consts')}));process.exit(0);}
if(input.mode==='progression'){
 const cfg=load('serverConfig'),role=cfg.ROLE.FUNS;
 const values={starCosts:Array.from({length:20},(_,i)=>role.getUpgradeCost(i)),awakeCosts:Array.from({length:20},(_,i)=>role.getAwakeCost(i)),maxLevels:Array.from({length:31},(_,i)=>role.getMaxLevel(100,i,0)),soulCosts:{},soulMaxLevels:{},powerFactors:{}};
 for(const sp of [false,true]){values.soulCosts[+sp]={};for(let type=1;type<=9;type++)values.soulCosts[+sp][type]=Array.from({length:10},(_,i)=>role.getSoulCost(type,i+1,sp));}
 for(let star=1;star<=20;star++)values.soulMaxLevels[star]=Object.fromEntries(Array.from({length:9},(_,i)=>[i+1,role.getSoulMaxLevel(i+1,50,star)]));
 const base={hp:0,atk:0,def:0,mdef:0};
 for(const key of new Set([...role.getPower.toString().matchAll(/e\.(\w+)/g)].map(m=>m[1])))values.powerFactors[key]=role.getPower({...base,[key]:1},0,0);
 process.stdout.write(JSON.stringify(values));process.exit(0);
}
if(input.mode==='rolePowerAudit'){
 const R=load('serverConfig').ROLE;
 fs.writeFileSync(1,JSON.stringify(input.cases.map(c=>({power:Math.floor(R.FUNS.getPower(c.attr,c.skillLevels,c.evolveSkills)),breakAttr:R.FUNS.getBreakAttr(c.star)}))));process.exit(0);
}
if(input.mode==='practiceRewards'){
 const cfg=load('serverConfig');
 process.stdout.write(JSON.stringify(input.cases.map(c=>c.mode==='practice'?cfg.PRACTICE.FUNS.getRewardDropList(c.type,c.level,c.trainingLevel,c.ratio,c.raid):cfg.SIX_PRACTICE.FUNS.getRewardDropList(c.vip,c.ratio))));process.exit(0);
}
if(input.mode==='clientTeam'){
 const source=fs.readFileSync(path.join(__dirname,'../client/main.decoded.js'),'utf8');
 const start=source.indexOf('F.buildBattleTeam = function('),end=source.indexOf('F.buildBlessingSkills = function(',start);
 if(start<0||end<0)throw Error('Missing original team builder');
 const F={};vm.runInNewContext(source.slice(start,end),{F,t:load('underscore'),o:load('dataApi'),u:load('serverConfig'),l:{clone:x=>JSON.parse(JSON.stringify(x))}});
 const p=input.player;process.stdout.write(JSON.stringify(F.buildBattleTeam(p.id,(input.shipIndices||[]).map(i=>p.bag.items[i]),input.indices.map(i=>p.team.roles[i]),null,input.hpMap,input.mpMap)));process.exit(0);
}
const main=load('battleMain'),fight=load('battle.fightHandler');
if(input.mode==='cooperativeClient'){
 const src=fs.readFileSync(path.join(__dirname,'../client/main.decoded.js'),'utf8');
 const F={};const bs=src.indexOf('F.buildBattleTeam = function('),be=src.indexOf('F.buildBlessingSkills = function(',bs);
 vm.runInNewContext(src.slice(bs,be),{F,t:load('underscore'),o:load('dataApi'),u:load('serverConfig'),l:{clone:x=>JSON.parse(JSON.stringify(x))}});F.getPreLoadInfos=()=>({});
 const teamMode=input.cooperativeMode==='teamBattle';const name=teamMode?'teamBattleScene':'prestigeBattleScene';
 const modStart=src.indexOf(name+': [ function(');const start=src.indexOf(teamMode?'onViewTeamChallenge_: function(a) {':'onSelectAttackTeamChallenge_: function(a) {',modStart);
 const end=src.indexOf(teamMode?'\nonViewTeamClose_:':'\nonCreate_:',start);let method=src.slice(src.indexOf('function(',start),end).replace(/,\s*$/,'');
 method=method.replace('for (var a, o, d = e._temp.attackTeamInfo,','for (var a = e._temp.seed, o, d = e._temp.attackTeamInfo,').replace('for (var k, f, b = {}, v = {}, S = {}, T = 1, M = {};','for (var k = e._temp.seed, f, b = {}, v = {}, S = {}, T = 1, M = {};');
 let result;const api={choose:(a,b,cb)=>cb({_temp:{attackTeamInfo:JSON.parse(JSON.stringify(input.attack)),defenseTeamInfo:JSON.parse(JSON.stringify(input.defense)),seed:input.seed}}),challenge:(a,b,isWin,winPlayerIdMap,damageMapMap,seed)=>{result={isWin,winPlayerIdMap,damageMapMap,seed};}};
 const sink={addLoading(){},removePanel(){},addHintPanel(){throw Error('Client rejected battle');}};
 const ctx={e:load,t:load('underscore'),n:{clone:x=>JSON.parse(JSON.stringify(x))},r:sink,o:{t:x=>x},console:{log(){}},Date};
 if(teamMode)Object.assign(ctx,{d:{player:{extra:{teamBattle:{myTeamInfos:[{...input.attack,attackTimes:0}]}}}},v:load('serverConfig').TEAM_BATTLE.CONSTS,u:api,b:F,l:main,s:load('battle.consts'),c:{}});
 else Object.assign(ctx,{b:load('serverConfig').PRESTIGE_BATTLE.CONSTS,h:api,y:F});
 vm.runInNewContext('('+method+')',ctx).call({viewTeamPanel:{}},{target:{data:teamMode?{defenderTeamId:input.defense.teamId}:{teamInfo:{...input.attack,attackTimes:0},defenderTeamId:input.defense.teamId}}});
 if(!result)throw Error('No original cooperative challenge callback');process.stdout.write(JSON.stringify(result));process.exit(0);
}
if(input.mode==='expedition'||input.mode==='timePeak'){
 const trace={},useSkill=fight.useSkill;
 fight.useSkill=function(teamId,skillId){if(input.auto){const tick=this.area.timer.tickNumber;(trace[tick]||(trace[tick]=[])).push({teamId,skillId});}return useSkill.call(this,teamId,skillId);};
 const manual=main.genManualSkillInfo(input.team,input.defender);main.manualShipSkillIds=manual.shipSkillIds;main.manualSkillIds=manual.roleSkillIds;
 main.manualRecordMap=input.manualRecordMap||{};main.isAuto=!!input.auto;main.isInstant=true;main.isShow=false;main.battleType=load('battle.consts').BATTLE_TYPE[input.mode==='timePeak'?'TIME_PEAK':'EXPEDITION'];main.damageMap={};main.usedMap={};main.setSeed(input.seed);fight.pkBattle(input.team,input.defender);
 process.stdout.write(JSON.stringify({isWin:main.isWin,tickNumber:fight.area.timer.tickNumber,attacker:fight.team1,defender:fight.team2,records:trace}));process.exit(0);
}
if(input.mode==='boss'){
 if(!['TAIL','BOSS','GUILD_BOSS'].includes(input.bossType))throw Error('Unknown boss mode');
 main.BOSS_CONFIG=input.config;main.manualRecordMap=input.manualRecordMap||{};main.setSeed(input.seed);
 let outcome;
 if(input.bossType==='TAIL')outcome=main.tailBattleInstant(input.team,input.defender,!!input.auto);
 else if(input.bossType==='BOSS')outcome=main.bossBattleInstant(input.team,input.defender,!!input.auto);
 else outcome=main.guildeBossBattleInstant(input.team,input.defender,!!input.auto);
 const boss=fight.area.getEntityBy({teamId:2,idx:0})[0];
 process.stdout.write(JSON.stringify({...outcome,bossHp:boss?boss.hp:0,tickNumber:fight.area.timer.tickNumber,damageMap:main.damageMap}));process.exit(0);
}
if(input.mode==='bestOfThree'||input.mode==='series'){
 const needed=input.mode==='series'?Math.floor(input.pairs.length/2)+1:2;
 if(input.mode==='series'&&![3,5].includes(input.pairs.length))throw Error('Series requires three or five teams');
 const rounds=[];let wins=0,losses=0;
 for(const pair of input.pairs){
  const outcome=main.pkBattleInstant(pair.team,pair.defender,input.seed||1);
  rounds.push({key:pair.key,isWin:outcome.isWin,damageMap:JSON.parse(JSON.stringify(main.damageMap))});
  outcome.isWin?wins++:losses++;
  if(wins===needed||losses===needed)break;
 }
 process.stdout.write(JSON.stringify({isWin:wins===needed,rounds}));process.exit(0);
}
if(input.mode==='pvp'||input.mode==='practice'||input.mode==='island'){
 const outcome=input.mode==='island'?main.islandBattleInstant(input.team,input.defender,input.seed||1):input.mode==='practice'?main.practiceBattleInstant(input.team,input.defender,input.seed||1):main.pkBattleInstant(input.team,input.defender,input.seed||1);
 process.stdout.write(JSON.stringify({...outcome,diedNum:main.diedNum,tickNumber:fight.area.timer.tickNumber,damageMap:main.damageMap,attacker:fight.team1,defender:fight.team2}));process.exit(0);
}
main.rolesCount=input.team.roles.length;main.isAuto=!!input.auto;main.isInstant=true;main.isShow=false;
main.battleType=load('battle.consts').BATTLE_TYPE.SMAP;
const manual=main.genManualSkillInfo(input.team);main.manualShipSkillIds=manual.shipSkillIds;main.manualSkillIds=manual.roleSkillIds;
main.setSeed(input.seed||1);main.manualRecordMap=input.manualRecordMap1||{};
const trace={};const originalUse=fight.useSkill;
fight.useSkill=function(teamId,skillId){if(input.auto){const zone=trace[this.zoneId]||(trace[this.zoneId]={});const tick=this.area.timer.tickNumber;(zone[tick]||(zone[tick]=[])).push({teamId,skillId});}return originalUse.call(this,teamId,skillId);};
fight.smapBattle(input.team,input.smapId,{});
while(main.isWin&&fight.zoneId<main.zoneCount){main.manualRecordMap=input.manualRecordMap2||{};fight.smapBattleNext();}
const last=events.at(-1);if(!last)throw Error('Battle did not produce an outcome');
process.stdout.write(JSON.stringify({isWin:main.isWin,star:last.star,seed:main.seed,tickNumber:fight.area.timer.tickNumber,zoneId:fight.zoneId,zones:main.zoneCount,team:fight.team,records:trace}));
