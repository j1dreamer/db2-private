"""Compare periodic damage/healing decisions and ordered HP commands."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(338);cases=[]
for i in range(2200):
 target={'entityId':2,'teamId':2,'hp':r.choice([10,500,1000]),'maxHp':1000,'hitMaxHpRate':r.choice([0,.1,.5]),'invincible':r.choice([True,False]),'singleBoss':r.choice([True,False]),'hitDmgRate':r.choice([0,.5,1]),'redHitDmgRate':r.choice([0,.2]),'redHitPctDmgRate':r.choice([0,.2]),'reboundDmgRate':r.choice([0,.2]),'reboundDmgHp':r.choice([0,100]),'reboundDmgHpBuffMap':{},'skipHitRate':r.choice([0,.5,1]),'recoverHpSilence':r.choice([True,False]),'recoverHpBeDmg':r.choice([True,False]),'died':False,'isSummon':False,'buffs':{}}
 if target['reboundDmgHp']:target['reboundDmgHpBuffMap']={'a':{'statusData':{'val':30}},'b':{'statusData':{'val':70}}}
 if i%5==0:target['buffs']['hitDmgRate']=[{'data':{'extra':{'ifVal':r.choice([-.5,.5]),'val':.1}},'growthVal':.1}]
 attacker={'entityId':1,'teamId':1,'attackValue':r.choice([100,1000]),'invincible':r.choice([True,False]),'missReboundRate':r.choice([0,.3,1])}
 extra={'growth':r.choice([0,.1]),'isShow':r.choice([True,False]),'ignoreInvincible':r.choice([True,False]),'isMustHit':r.choice([True,False]),'isSkipRedHitDmg':r.choice([True,False]),'isKeep':r.choice([True,False]),'save':r.choice([0,.1,.5]),'maxDmg':r.choice([0,50,1000])}
 mode=r.choice(['hpRate','maxHpRate','atk2HpRate','dmg','lostHp2HpRate','none'])
 if mode!='none':extra[mode]=r.choice([-1,0,.1,.5,100])
 buff={'kindId':1,'type':3,'dynamicType':3,'skillLevel':r.choice([1,2]),'skillData':{'kindId':99,'isMustHit':r.choice([True,False]),'killBuffIds':[]},'extra':extra}
 cases.append({'target':target,'attacker':attacker,'buff':buff,'battle':r.choice(['SMAP','ARENA_PK','BOSS']),'randoms':[r.random(),r.random()]})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_dynamic_reference.cjs'),str(root/'server/battle_modules')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if not same(j,q):raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'periodic damage scenarios')
