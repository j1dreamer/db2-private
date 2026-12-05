"""Compare ID-resolved real game buffs with the original runtime."""
import json,math,random,subprocess,sys
from pathlib import Path
r=random.Random(368);here=Path(__file__).resolve().parent;root=Path(sys.argv[1]);raw=json.loads((root/'tables/buffData.json').read_text());rows=[dict(zip(raw[0],row)) for row in raw[1:]];ids=[225,242,20007,200013,20104,20105,20106];table=[row for row in rows if row.get('kindId') in ids];cases=[]
for i in range(1000):
 def role(id,team):return {'entityId':id,'teamId':team,'died':False,'type':'role','atk':100,'mp':r.choice([0,30,80]),'maxMp':100,'mpPct':0,'addMpRecoverRate':0,'keepMp':0,'mpSkillId':r.choice([0,123]),'fightSkills':{'123':{'data':{'autoClearControl':False}}},'curSkillId':0,'isManual':True,'isSummon':False,'unReduceMp':False,'unRecoverMp':False}
 entries=r.sample(ids,r.randint(0,4));cases.append({'entities':[role(1,1),role(2,2),role(3,1)],'entries':entries,'table':table,'rolls':[r.random() for _ in range(5)],'auto':r.choice([True,False]),'dt':[r.choice([.1,.25,.5,1]) for _ in range(r.randint(1,10))]})
text=''.join(json.dumps(c,ensure_ascii=False)+'\n' for c in cases);j=subprocess.run(['node',str(here/'combat_catalog_runtime_reference.cjs'),str(root/'server/battle_modules/battle.buff.js'),str(root/'server/battle_modules/battle.character.js'),str(root/'server/battle_modules/battle.scheduler.js')],input=text,text=True,capture_output=True,check=True);p=subprocess.run([sys.argv[2],str(root/'tables')],input=text,text=True,capture_output=True,check=True);a,b=j.stdout.splitlines(),p.stdout.splitlines();assert len(a)==len(b)==len(cases)
def same(x,y):
 if isinstance(x,dict):return isinstance(y,dict) and x.keys()==y.keys() and all(same(v,y[k]) for k,v in x.items())
 if isinstance(x,list):return isinstance(y,list) and len(x)==len(y) and all(same(u,v) for u,v in zip(x,y))
 if isinstance(x,float):return isinstance(y,(int,float)) and math.isclose(x,y,rel_tol=1e-12,abs_tol=1e-12)
 return x==y
for i,(x,y) in enumerate(zip(a,b)):
 if not same(json.loads(x),json.loads(y)):raise AssertionError((i,cases[i]['entries'],json.loads(x),json.loads(y)))
print('Matched',len(cases),'real catalog buff sequences')
