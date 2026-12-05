"""Exercise supported static buffs from the shipped catalog against game code."""
import json,math,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent
raw=json.loads((root/'tables/buffData.json').read_text());rows=[dict(zip(raw[0],r)) for r in raw[1:]];cases=[];meta={'symbol','growth','isUnRemove','isNoOneTimes','maxHpRateShield','attackerMaxHpRateShield'}
for row in rows:
 if row.get('type')!=2 or not isinstance(row.get('extra'),dict):continue
 e=row['extra'];symbol=e.get('symbol')
 if symbol not in ('+','*') or any(e.get(k) for k in ('mp','maxMpRate','isNoSet','useActivateIds','clearActivateIds')):continue
 if any(not isinstance(v,(int,float)) or isinstance(v,bool) for k,v in e.items() if k not in meta):continue
 level=1
 if symbol=='*' and any(v+(e.get('growth') or 0)*level==0 for k,v in e.items() if k not in meta):continue
 c={k:100 for k in e if k not in meta};c.update({'maxHp':1000,'hp':600,'hpPct':60})
 for k in ('shieldHp','defShieldHp','mDefShieldHp','reboundDmgHp'):c[k+'BuffMap']={}
 d={**row,'skillData':{'kindId':1},'skillLevel':level};cases.append({'character':c,'attacker':{'maxHp':2000},'data':d,'remove':True})
text=''.join(json.dumps(c,ensure_ascii=False)+'\n' for c in cases)
j=subprocess.run(['node',str(here/'combat_static_reference.cjs'),str(root/'server/battle_modules/battle.buff.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([probe],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i],json.loads(x),json.loads(y)))
print('Matched',len(cases),'shipped static buff definitions')
