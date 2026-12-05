"""Adventure access and per-mode limits versus the current server."""
import copy,json,random,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server import adventure
big,small=adventure.maps();rng=random.Random(327);now=int(time.time()*1000)
allstars={}
for s in small.values():
 b=big[s['bmapId']];allstars.setdefault(str(b['type']),{}).setdefault(str(b['kindId']),{})[str(s['kindId'])]=3
base={'level':100,'vip':{'level':16,'buyMapType5Times':1,'buyMapType6Times':2},'smapStarMap':allstars,'smapTimesMap':{}}
cases=[]
for m in rng.sample(list(small.values()),130):
 b=big[m['bmapId']];typ=b['type'];bid=b['kindId'];sid=m['kindId']
 for mode in ('full','none','low','used'):
  p=copy.deepcopy(base)
  if mode=='none':p['smapStarMap']={}
  if mode=='low':p['level']=1
  if mode=='used':p['smapTimesMap']={str(typ):{str(bid):{str(sid):3},'999':{'3':2}}}
  cases.append({'player':p,'smapId':sid,'now':now})
r=subprocess.run([sys.argv[2],str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for case,line in zip(cases,lines):
 p=case['player'];sid=case['smapId'];b,s=adventure.map_info(sid)
 try:
  adventure.check_open(p,b,s);limit,used=adventure.limit(p,b,s);want={'limit':limit,'used':used}
 except ValueError:want={'error':True}
 got=json.loads(line)
 if got!=want:raise AssertionError((sid,case['player']['level'],got,want))
print('Matched',len(cases),'stage access and limit cases')
