"""Differential checks for static energy buff application and expiry."""
import json, math, random, subprocess, sys
from pathlib import Path
root=Path(sys.argv[1]); probe=sys.argv[2]; here=Path(__file__).resolve().parent; r=random.Random(4821); cases=[]
for i in range(2000):
 c={'type':r.choice(['role','missile']),'mp':r.choice([0,25,60,100]),'maxMp':100,'maxMpRate':r.choice([.5,1,1.5]),'mpPct':0,'addMpRecoverRate':r.choice([0,.2]),'unRecoverMp':r.choice([False,True]),'unReduceMp':r.choice([False,True]),'isSummon':False,'mpSkillId':0,'teamId':1,'fightSkills':{},'keepMp':0,'curSkillId':0,'isManual':False}
 sym=r.choice(['+','*']); key=r.choice(['mp','maxMpRate']); val=r.choice([.5,1,1.5,2]) if sym=='*' else r.choice([-20,-.2,.2,20]); extra={'symbol':sym,'growth':r.choice([0,.1]),key:val}
 if i%9==0: extra['isUnRemove']=True
 if i%7==0: extra['isNoOneTimes']=True
 cases.append({'character':c,'auto':r.choice([True,False]),'remove':r.choice([True,False]),'data':{'kindId':1,'effect':'e','skillLevel':r.choice([1,2]),'skillData':{},'extra':extra}})
text=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_static_energy_reference.cjs'),str(root/'server/battle_modules/battle.buff.js'),str(root/'server/battle_modules/battle.character.js')],input=text,text=True,capture_output=True)
rust=subprocess.run([probe],input=text,text=True,capture_output=True)
if js.returncode: raise RuntimeError(js.stderr)
if rust.returncode: raise RuntimeError(rust.stderr)
a,b=js.stdout.splitlines(),rust.stdout.splitlines(); assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict): return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list): return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float): return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 j,q=json.loads(x),json.loads(y)
 if not same(j,q): raise AssertionError((i,cases[i],j,q))
print('Matched',len(cases),'static energy buff scenarios')
