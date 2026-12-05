"""Compare resolved event-offer execution with the existing Python server."""
import copy,datetime,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import inventory,offer_shops
now=1_800_000_000_000;inventory.time.time=lambda:now/1000;day=datetime.datetime.fromtimestamp(now/1000,datetime.timezone(datetime.timedelta(hours=7))).date().isoformat();rng=random.Random(943);cases=[]
for _ in range(300):
 currency=rng.choice(('gem','voucher','free'));action=rng.choice(('buyGemGoods','costTopUpPoint','free'));price=0 if currency=='free' else rng.randrange(1,101);ident=1500000001;mode=rng.choice(('daily','event'));start=now//1000-rng.randrange(10000);shop={'id':'sample','name':'Thử','kind':rng.choice(('offer','newHero')),'enabled':rng.choice((True,True,False)),'start':start,'end':now//1000+10000,'repeat':'none','cycleHours':rng.choice((0,24)),'limitPeriod':mode,'heroes':[100101,100201]}
 row={'id':ident,'enabled':rng.choice((True,True,False)),'currency':currency,'price':price,'limit':rng.randrange(1,4),'rewards':[{'entityId':121,'count':2,'extra':{}}],'rotationRewards':([{'entityId':119,'count':1,'extra':{}},{'entityId':120,'count':2,'extra':{}}] if shop['kind']=='newHero' and rng.choice((True,False)) else [])};shop['rows']=[row]
 counts={};key=rng.choice((str(ident),day+':'+str(ident),'period:'+str(start)+':'+str(ident)))
 if rng.choice((True,False)):counts[key]=rng.randrange(4)
 if rng.choice((True,False)):shop['dailyCarryDate']=day
 p={'privateDay':day,'gem':rng.randrange(101),'costGem':0,'privateCommerce':{'offerCounts':{'sample':counts}},'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':2,'count':rng.randrange(101)}}},'buyGoodsTimesMap':{},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'vip':{'level':0},'shop':{}}
 args={'id':ident,'costGem':price if rng.choice((True,False)) else price+1}if action=='buyGemGoods'else {'goodsId':ident};cases.append({'player':p,'shop':shop,'action':action,'args':args,'index':0,'now':now})
proc=subprocess.run([sys.argv[2],str(Path(sys.argv[1]).resolve()/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 got=json.loads(line);p=copy.deepcopy(c['player'])
 try:
  with patch.object(offer_shops,'active_shops',lambda *_:[c['shop']]):
   result=offer_shops.claim_free(None,p,('topUpMoneyNewRole_' if c['shop']['kind']=='newHero' else 'privateOfferShop_')+'sample',0) if c['action']=='free' else offer_shops.purchase(None,p,c['action'],c['args'])
  assert got=={'player':p,'result':result},(c,got,p,result)
 except ValueError:assert 'error'in got and got['player']==c['player'],(c,got)
print('Matched',len(cases),'resolved event offer cases')
