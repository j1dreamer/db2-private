"""Ship progression differential tests. Python reference is test-only."""
import copy,json,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1]).resolve();probe=sys.argv[2];sys.path.insert(0,str(root))
from server import inventory,bag_actions
from server.profile import table
now=int(time.time()*1000);inventory.time.time=lambda:now/1000;exp={r['level']:r['shipExp'] for r in table('experience')};cases=[]
for row in table('ship'):
 for level in (1,30,99,100):
  for star in (1,3,10):
   for action in ('upgradeShipStar','upgradeShipSkill','upgradeShip','addShipExperience'):
    item=inventory.model(row['kindId']);item.update(idx=1,level=level,star=star,skillLevel=1,experience=0,nextLevelExp=exp[level]);inventory.ship_attrs(item)
    p={'coin':100000000,'gem':100000,'costGem':0,'vip':{'level':0,'shipUpgradeLevelTimes':0},'bag':{'lastIdx':3,'items':{'1':item,'2':{'idx':2,'kindId':108,'count':100000},'3':{'idx':3,'kindId':row['fragmentId'],'count':100}}}}
    cases.append({'player':p,'action':action,'args':{'experience':200},'now':now})
r=subprocess.run([probe,str(root/'tables')],input=''.join(json.dumps(c)+'\n' for c in cases),text=True,capture_output=True,check=True);lines=r.stdout.splitlines();assert len(lines)==len(cases),(len(lines),len(cases),r.stderr)
for c,line in zip(cases,lines):
 p=copy.deepcopy(c['player']);got=json.loads(line)
 try:
  bag_actions.ship(p,p['bag']['items']['1'],c['action'],c['args']);inventory.ship_attrs(p['bag']['items']['1']);want={'player':p};assert got==want,(c,want,got)
 except ValueError:assert got['player']==c['player'] and 'error' in got,(c,got)
print('Matched',len(cases),'ship progression and guard cases')
