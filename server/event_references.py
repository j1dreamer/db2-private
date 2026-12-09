"""Visible screenshot values. Hidden rates and unidentifiable slots are not inferred."""
from .inventory import entity

def catalog():
 from .admin import item_view
 def loot(rows):return [{'entityId':k,'count':n,'item':item_view(entity(k))}for k,n in rows]
 wheels={
  'luck':[(322,1),(321,1),(102,500),(20003,30),(341,10),(22001,6),(23002,30),(50350,10)],
  'vip':[(50430,10),(50220,10),(323,1),(331,1),(701,1),(342,3),(21001,5),(313,1)],
  'svip':[(324,1),(100,200000),(702,1),(50250,15),(314,1),(343,1),(332,1),(50530,15)],
 }
 from .dream_rotation import default_board
 board=default_board()
 return {'source':'user-reference-screenshots','ratesVerified':False,'slotOrderVerified':True,'requiresReview':False,
  'wheels':[{'type':kind,'entries':loot(rows),'rates':None,'identityNeedsReview':kind=='vip'}for kind,rows in wheels.items()],
  'ruinsShop':{'currency':item_view(entity(93)),'enabledByDefault':False,'rows':[{'item':item_view(entity(k)),'entityId':k,'count':count,'price':price,'maxBuyTimes':limit}for k,count,price,limit in [(604,1,888,1),(724,1,200,10),(601,1,888,1),(60005,1,150,5),(60006,1,666,3),(60007,2000,100,20)]]},
  'dream':{'lap':loot([(93,100)]),'board':{str(k):v if v=='event'else loot([(r['entityId'],r['count']) for r in v])for k,v in board.items()},'unmappedSlots':[]},
  'limitedOffers':[{'originalPriceLabel':'Free','limit':1,'rewards':loot([(102,50)])},{'originalPriceLabel':'1.28 ¥','limit':1,'rewards':loot([(94,1),(98,1280)])},{'originalPriceLabel':'6.48 ¥','limit':3,'rewards':loot([(94,4),(98,6480)])},{'originalPriceLabel':'10 ¥','limit':99,'rewards':loot([(95,2),(98,10000)])}],
  'sp':{'roleId':107804,'costGem':2000,'dailyGemLimit':60,'maxLuck':100,'rates':None}}
