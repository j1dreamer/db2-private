const {chromium}=require('playwright'),fs=require('fs'),path=require('path');
const base=process.env.DB2_QA_URL,token=process.env.DB2_QA_TOKEN,out=process.env.DB2_QA_OUTPUT;
(async()=>{
 const b=await chromium.launch({headless:true,executablePath:process.env.DB2_QA_BROWSER||'/usr/bin/chromium',args:['--no-sandbox']}),p=await b.newPage({viewport:{width:390,height:844}}),errors=[];p.on('pageerror',e=>errors.push(e.message));
 await p.goto(base+'/admin');await p.locator('#token').fill(token);await p.locator('#loginForm button[type=submit]').click();await p.locator('#view h1').waitFor();
 await p.evaluate(()=>{location.hash='economy'});await p.locator('[data-act="eco-tab"][data-id="goods"]').waitFor();await p.locator('[data-act="eco-tab"][data-id="goods"]').click();await p.locator('[data-act="eco-newhero"]').click();
 await p.locator('#editForm [name=id]').fill('QA_HERO');await p.locator('#editForm [name=enabled]').check();await p.locator('#editForm button[type=submit]').click();
 try{await p.waitForFunction(()=>!document.querySelector('#modal').open,{},{timeout:8000})}catch{throw Error(await p.locator('.form-error').last().innerText())}
 const r=await p.request.get(base+'/admin/economy?shop=1',{headers:{'X-DB2-Admin-Token':token}}),data=await r.json(),shop=data.offerShops.find(x=>x.id==='QA_HERO');
 if(!shop||shop.kind!=='newHero'||shop.heroes[0]!==105204||shop.rows.length!==3||shop.rows[0].currency!=='free')throw Error('Shop không lưu đúng cấu hình');
 if(errors.length)throw Error(errors.join('; '));await b.close();fs.mkdirSync(out,{recursive:true});fs.writeFileSync(path.join(out,'report.json'),JSON.stringify({passed:true,flows:['new-hero-mobile-create','native-panel-data','free-and-voucher'] }));console.log('New Hero admin UI OK');
})().catch(e=>{console.error(e);process.exit(1)});
