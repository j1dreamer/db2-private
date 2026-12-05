// Test-only: execute recovered original generator for comparison.
const fs=require('fs'),vm=require('vm'),readline=require('readline');
const file=process.argv[2],source=fs.readFileSync(file,'utf8');const start=source.indexOf('function('),end=source.lastIndexOf('}, {');
const mod={exports:{}};vm.runInNewContext('('+source.slice(start,end)+'})',{cc:{_RF:{push(){},pop(){}}},Math,Number})(()=>{},mod,mod.exports);
readline.createInterface({input:process.stdin}).on('line',line=>{const x=JSON.parse(line);mod.exports.srand(x.seed);console.log(JSON.stringify(Array.from({length:x.count},()=>mod.exports.rand())));});
