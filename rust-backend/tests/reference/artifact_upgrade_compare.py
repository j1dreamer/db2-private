"""Upgrade decisions and atomicity compared with reference; Python is test-only."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import bag_actions,inventory
entities=inventory.entities();now=int(time.time()*1000);inventory.time.time=lambda:now/1000
allrows=[(k,v) for k,v in entities.items() if v['type'] in ('artifact','fruit')];cases=[]
def make(kind,row,star,times,increase,draw):
 p={'gem':1000000,'costGem':0,'bag':{'lastIdx':2,'items':{'1':{'idx':1,'kindId':kind,'count':1,'star':star,'increaseTimes':times},'2':{'idx':2,'kindId':row['fragmentId'],'count':100}}}}
 return {'player':p,'typ':row['type'],'increase':increase,'draw':draw,'now':now}
for kind,row in allrows:
 cases.append(make(kind,row,1,0,False,0));cases.append(make(kind,row,1,0,True,0))
for kind,row in allrows[::max(1,len(allrows)//12)]:
 for star in range(1,11):
  for times in range(6):
   for increase in (False,True):
    for draw in (0,499999,999999):cases.append(make(kind,row,star,times,increase,draw))
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 inventory.secrets.randbelow=lambda n:min(c['draw'],n-1);p=copy.deepcopy(c['player'])
 try:out=bag_actions.artifact_upgrade(p,p['bag']['items']['1'],c['typ'],c['increase']);want={'player':p,'result':out};got=json.loads(line);assert got==want,(c,want,got)
 except ValueError:
  got=json.loads(line);assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'artifact/fruit upgrades and guards')
