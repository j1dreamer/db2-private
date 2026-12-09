"""Recruitment pools transcribed from the supplied X7 rate screenshots."""
import copy
SCORES=[100,300,500,1000,2000,5000,10000,20000]

def _rows(data):return [{'entityId':kind,'count':count,'extra':{},'weight':weight} for kind,count,weight in data]
# Black: these integer weights total 9,980 and reproduce the displayed rounded percentages.
BLACK=_rows([(724,1,10),(50600,20,40),(50600,10,100),(39,2,130),(91,1,1000),(325,1,500),(39,1,300),(354,5,900),(354,1,1800),(50670,10,1300),(50680,10,1300),(50320,10,1300),(50280,10,1300)])
# The character selection chest is not selectable in the ENG client. Replace
# it with the supported 20-fragment selection box (preset 90000020).
BLACK[0].update(entityId=351,extra={'id':90000020})
GOKU=_rows([(k,5,1) for k in (82501,82601,82302,81202,80803,81602,80401,81701,80704,80302)])
BLACK_RANKING=[{'rankBegin':rank,'rankEnd':rank,'limit':limit,'rewards':[{'entityId':k,'count':n,'extra':{}} for k,n in ((724,chests),(354,boxes),(39,essence))]} for rank,limit,chests,boxes,essence in ((1,3000,3,800,100),(2,2500,2,600,80),(3,2000,2,300,60))]
for row in BLACK_RANKING:row['rewards'][0].update(entityId=351,extra={'id':90000020})
GOKU_RANKING=[{'rankBegin':rank,'rankEnd':rank,'limit':limit,'rewards':[{'entityId':351,'count':count,'extra':{'id':ident}} for ident in (90000010,90000020)]} for rank,limit,count in ((1,3000,11),(2,2500,9),(3,2000,8))]
def pool(name):return copy.deepcopy({'scorePoint2':BLACK,'scorePoint3':GOKU}.get(name,[]))
def ranking(name):return copy.deepcopy(BLACK_RANKING if name=='scorePoint2' else GOKU_RANKING if name=='scorePoint3' else [])
def milestones(name):
 ticket={'scorePoint2':91,'scorePoint3':92}.get(name)
 if ticket is None:raise ValueError('Không có mốc chiêu mộ X7')
 boxes=(90000010,90000010,90000010,90000010,90000020,90000020,90000020,90000020)
 counts=(1,3,5,10,20,50,100,200)
 return [[{'entityId':351,'count':1,'extra':{'id':box}},{'entityId':ticket,'count':count,'extra':{}}] for box,count in zip(boxes,counts)]

def apply_once(store):
 """Apply the newly supplied rates to existing configurations once only."""
 from . import liveops
 import json,time
 key='recruit-x7-rates-2026-12-v3'
 if liveops.record(store,key):return
 with store.transaction():
  if liveops.record(store,key):return
  changed=[]
  for name in ('scorePoint2','scorePoint3'):
   cfg=liveops.configured(store,name)
   options=cfg.get('options',{})
   if options:
    options['pool']=pool(name);options['scores']=list(SCORES);options['boxes']=milestones(name)
    options['ranking']=ranking(name)+[r for r in options.get('ranking',[])if r.get('rankBegin',0)>3]
    liveops.put(store,'activity:'+name,cfg);changed.append(name)
   # Fix rewards for ongoing leaderboard periods as well, before settlement.
   existing=store.db.execute('SELECT period,ranking FROM recruit_periods WHERE name=? AND settled=0 AND end>?',(name,int(time.time()))).fetchall()
   for period_row in existing:
    saved=json.loads(period_row['ranking']);fixed=ranking(name)+[r for r in saved if r.get('rankBegin',0)>3]
    store.db.execute('UPDATE recruit_periods SET ranking=? WHERE name=? AND period=? AND settled=0',(json.dumps(fixed,ensure_ascii=False),name,period_row['period']))
  liveops.put(store,key,{'changed':changed,'at':int(time.time())})
