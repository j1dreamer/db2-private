"""Compare numeric buff application, shield tracking, and removal."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(903);cases=[]
attrs=['atk','def','mdef','maxHp','hp','atkParam','defParam','shieldHp','defShieldHp','mDefShieldHp','reboundDmgHp','reviveMaxHpRate']
for i in range(2000):
 c={k:r.choice([0,10,100,1000]) for k in attrs};c['maxHp']=1000;c['hpPct']=c['hp']/10
 for k in ['shieldHp','defShieldHp','mDefShieldHp','reboundDmgHp']:c[k+'BuffMap']={}
 symbol=r.choice(['+','*']);extra={'symbol':symbol,'growth':r.choice([0,.1])};selected=r.sample(attrs,r.choice([1,1,1,2]))
 for k in selected:extra[k]=r.choice([.5,1,1.5,10]) if symbol=='*' else r.choice([-10,0,10,100])
 if i%13==0:extra['maxHpRateShield']=.2
 if i%17==0:extra['attackerMaxHpRateShield']=.3
 if i%9==0:extra['isUnRemove']=True
 if i%7==0:extra['isNoOneTimes']=True
 data={'kindId':1,'effect':'effectA','skillLevel':r.choice([1,2]),'skillData':{},'extra':extra}
 cases.append({'character':c,'attacker':{'maxHp':2000},'data':data,'remove':r.choice([True,False])})
text=''.join(json.dumps(c)+'\n' for c in cases);js=subprocess.run(['node',str(here/'combat_static_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=text,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(float,int)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if not same(j,q):raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'static buff scenarios')
