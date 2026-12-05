"""Compare damage/healing, shields, buffs and RNG consumption with the game."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(727);cases=[]
att_defaults={'attackValue':1200,'teamId':1,'initSkillId':100,'extraInitAtkDmg':0,'extraAtkDmg':0,'addDmgRate':1,'addDmgRate2':0,'atkDmgRate':0,'skill0AddDmgRate':0,'soulAddDmgRate':0,'crit':100,'extraCritRate':0,'critRate':0,'critDmgRate':1.5,'addCritDmgRate':0,'atkShieldExtDmgRate':0,'dmg2HpRate':0,'skillDmg2HpRate':0,'buffs':{}}
def_defaults={'defenceValue':500,'magicDefenceValue':450,'hitDmgRate':1,'hitMdmgRate':1,'maxHp':10000,'extraHitDmg':0,'soulHitDmgRate':0,'ignoreAddDmgRate':0,'ignoreAddDmgRate2':0,'redHitDmgRate':0,'addRecoverHpRedHitDmgRate':0,'ignoreSoulAddDmgRate':0,'hpPct':.5,'ignoreCritRate':0,'shieldHp':0,'shieldHitDmgRate':1,'defShieldHp':0,'mDefShieldHp':0,'linkDmgRate':0,'deLinkDmgRate':0,'unDmg2HpRate':0,'immuneInitDmg':False,'dmgBe1Rate':0,'buffs':{},'defShieldHpBuffMap':{},'mDefShieldHpBuffMap':{},'shieldHpBuffMap':{}}
for i in range(1200):
 a=att_defaults.copy();a['buffs']={};d=def_defaults.copy();d['buffs']={};
 for o,keys in [(a,['extraInitAtkDmg','extraAtkDmg']),(d,['extraHitDmg'])]:
  for k in keys:o[k]=r.choice([0,10,30])
 for k in ['addDmgRate','addDmgRate2','atkDmgRate','skill0AddDmgRate','soulAddDmgRate','extraCritRate','critRate','addCritDmgRate','atkShieldExtDmgRate','dmg2HpRate','skillDmg2HpRate']:a[k]=r.choice([0,.1,.3,1])
 for k in ['soulHitDmgRate','ignoreAddDmgRate','ignoreAddDmgRate2','redHitDmgRate','addRecoverHpRedHitDmgRate','ignoreSoulAddDmgRate','ignoreCritRate','linkDmgRate','deLinkDmgRate','unDmg2HpRate','dmgBe1Rate']:d[k]=r.choice([0,.1,.3,1])
 d.update(hpPct=r.choice([.1,.5,.9]),shieldHitDmgRate=r.choice([.5,1]),hitDmgRate=r.choice([.5,1]),hitMdmgRate=r.choice([.5,1]),immuneInitDmg=r.choice([True,False]))
 for k in ('shieldHp','defShieldHp','mDefShieldHp'):
  d[k]=r.choice([0,200,1500]);d[k+'BuffMap']={'a':{'statusData':{'val':d[k]*.3}},'b':{'statusData':{'val':d[k]*.7}}} if d[k] else {}
 if i%3==0:d['buffs']['hitDmgRate']=[{'data':{'extra':{'ifVal':r.choice([-.4,.4]),'val':.1}},'growthVal':.1}]
 if i%4==0:a['buffs']['addSkillDmgRate']=[{'data':{'extra':{'skillIds':[100],'val':20}}}]
 if i%5==0:d['buffs']['addHitSkillDmgRate']=[{'data':{'extra':{'skillIds':[100],'val':15}}}]
 kind=r.choice([100,101]);skill={'kindId':kind,'level':r.randrange(1,11),'data':{'kindId':kind,'attackType':r.choice([1,2,3]),'atkPer':r.choice([.5,1,2]),'initVal':100,'valGrowth':3,'ignoreDefRate':r.choice([0,.2]),'isMustHit':r.choice([True,False]),'extraCrit':r.choice([0,20]),'hpPctDmgRate':{'.4':.1,'-.2':.2} if i%3==0 else {},'hpPctCrit':r.choice([0,.8,-.2]),'extraCritDmgRate':.1,'dmg2HpRate':.1}}
 cases.append({'mode':'damage','attacker':a,'defender':d,'skill':skill,'context':{'battle':r.choice(['SMAP','EXPEDITION','ARENA_PK','PRACTICE','BOSS']),'expectDef':500,'expectCrit':200},'randoms':[r.random(),r.random()]})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_formula_reference.cjs'),str(root/'server/battle_modules/battle.formula.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 j=json.loads(x);q=json.loads(y)
 if not same(j,q):raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'damage, healing and shield cases')
