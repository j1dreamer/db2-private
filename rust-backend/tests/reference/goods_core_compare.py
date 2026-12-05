"""Compare resolved goods purchase rules with the existing Python server."""
import copy,json,random,subprocess,sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
from server import commerce,economy,inventory
now=1_800_000_000_000;inventory.time.time=lambda:now/1000;rng=random.Random(128);cases=[]
for _ in range(300):
 ident=rng.choice((1,2,3,901,902,903,904));action=rng.choice(('buyGemGoods','costTopUpPoint','costTopUpPoint2'));cost=rng.randrange(1,101);point=rng.randrange(1,101);offer={'enabled':rng.choice((True,True,False)),'cost':cost,'point':point,'limit':rng.randrange(0,4),'allowGem':rng.choice((True,False)),'rewards':'102x1' if ident>=901 else '119x1,2x1'}
 if rng.randrange(5)==0:offer['rewards']='999999999x1'
 args={'id':ident,'costGem':cost if rng.choice((True,False)) else cost+1}if action=='buyGemGoods'else {'goodsId':ident}
 p={'id':1,'gem':rng.randrange(101),'costGem':0,'bag':{'lastIdx':1,'items':{'1':{'idx':1,'kindId':2,'count':rng.randrange(101)}}},'privateCommerce':{'counts':{'goods:'+str(ident):rng.randrange(3)}},'buyGoodsTimesMap':{},'team':{'roles':{},'friendshipAttr':{},'titleAttr':{}},'vip':{'level':0},'shop':{}}
 for field in ('weekCardExpire','monthCardExpire','bigMonthCardExpire','yearCardExpire'):p[field]=now+rng.choice((-10000,10000))
 cases.append({'player':p,'action':action,'args':args,'offer':offer,'now':now})
proc=subprocess.run([sys.argv[2],str(Path(sys.argv[1]).resolve()/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=proc.stdout.splitlines();assert len(lines)==len(cases)
for c,line in zip(cases,lines):
 got=json.loads(line);p=copy.deepcopy(c['player']);ident=c['args'].get('id',c['args'].get('goodsId'))
 try:
  with patch.object(economy,'goods',lambda _store:{ident:c['offer']}):result=commerce.purchase(p,c['action'],c['args'])
  assert got=={'player':p,'result':result},(c,got,p,result)
 except ValueError:assert 'error' in got and got['player']==c['player'],(c,got)
print('Matched',len(cases),'resolved private goods purchase cases')
