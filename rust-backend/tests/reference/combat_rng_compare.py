"""Compare Rust battle RNG sequences against the original JS implementation."""
import json,random,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];here=Path(__file__).resolve().parent
rng=random.Random(281);seeds=[1,2,42,5489,2147483646,2147483647,4294967295]+[rng.randrange(1,2**32) for _ in range(30)];cases=[{'seed':s,'count':2000} for s in seeds];text=''.join(json.dumps(c)+'\n' for c in cases)
js=subprocess.run(['node',str(here/'combat_rng_reference.cjs'),str(root/'server/battle_modules/battle.mt_rand.js')],input=text,text=True,capture_output=True,check=True)
rust=subprocess.run([probe],input=text,text=True,capture_output=True,check=True);a=js.stdout.splitlines();b=rust.stdout.splitlines();assert len(a)==len(b)==len(cases)
for c,x,y in zip(cases,a,b):
 j=json.loads(x);r=json.loads(y)
 if j!=r:raise AssertionError((c['seed'],next((i,u,v) for i,(u,v) in enumerate(zip(j,r)) if u!=v)))
print('Matched',len(cases)*2000,'battle RNG outputs over',len(cases),'seeds')
