"""Compare deterministic timer event order, skill recording and closure."""
import json,math,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent;r=random.Random(177);cases=[]
for i in range(600):
 manual={str(t):[{'teamId':r.choice([1,2]),'skillId':r.randrange(1,9)}] for t in (1,3,26)}
 ops=[{'ms':r.choice([1,50,100,250,1000,3000]),'pending':([{'teamId':r.choice([1,2]),'skillId':r.randrange(1,9)}] if r.randrange(3)==0 else [])} for _ in range(4)]
 cases.append({'delay':r.choice([.1,.2,.25,.5]),'debug':r.choice([True,False]),'instant':r.choice([True,False]),'battle':r.choice(['SMAP','TAIL','BOSS','GUILD_BOSS','ARENA']), 'manual':manual,'ops':ops,'closeAt':r.choice([None,1,3,25,50])})
data=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_timer_reference.cjs'),str(root/'server/battle_modules/battle.timer.js')],input=data,text=True,capture_output=True,check=True);rust=subprocess.run([probe],input=data,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for case,x,y in zip(cases,a,b):
 j=json.loads(x);q=json.loads(y);assert math.isclose(j.pop('total'),q.pop('total'),rel_tol=1e-13,abs_tol=1e-13)
 if j!=q:raise AssertionError((case,j,q))
print('Matched',len(cases),'battle timer scenarios')
