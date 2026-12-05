// Test-only adapter for the original recovered battle.formula module.
const fs=require('fs'),vm=require('vm'),readline=require('readline');
const source=fs.readFileSync(process.argv[2],'utf8'),start=source.indexOf('function('),end=source.lastIndexOf('}, {');let current;
const types={TAIL:'TAIL',BOSS:'BOSS',GUILD_BOSS:'GUILD_BOSS',SMAP:'SMAP'};
const mods={underscore:{include:(arr,v)=>arr.includes(v)},dataApi:{},'battle.consts':{BATTLE_TYPE:types},battleMain:{get battleType(){return current.battle},random:()=>current.random}};
const mod={exports:{}};vm.runInNewContext('('+source.slice(start,end)+'})',{cc:{_RF:{push(){},pop(){}}},Math,Number})(name=>mods[name],mod,mod.exports);
readline.createInterface({input:process.stdin}).on('line',line=>{current=JSON.parse(line);const f=mod.exports,x=current;let result;if(x.mode==='rebound')result=f.calReboundDamage(x.attacker,x.defender,x.damage,x.source,x.ignore);else result={circle:f.inRange(x.a,x.b,x.radius),x:f.inRangeX(x.a,x.b,x.radius),y:f.inRangeY(x.a,x.b,x.radius),left:f.inRangeXHalf(x.a,x.b,x.radius,'left'),right:f.inRangeXHalf(x.a,x.b,x.radius,'right'),distance:f.distance(x.a,x.b)};console.log(JSON.stringify(result));});
