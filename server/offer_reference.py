"""Visible X7 offers converted at 100 vouchers per yuan."""
from decimal import Decimal

def presets():
 def item(kind,count=1):return {'entityId':kind,'count':count,'extra':{}}
 def items(*pairs):return [item(kind,count)for kind,count in pairs]
 def free(kind,count=1):return {'enabled':True,'currency':'free','price':0,'limit':1,'rewards':[item(kind,count)]}
 def paid(limit,amount,items,original):
  return {'enabled':True,'currency':'voucher','price':int(Decimal(original.replace(' ¥','').replace(',','.'))*100),'limit':limit,'originalPrice':original,'rewards':[item(k,n) for k,n in items]+[item(98,amount)]}
 def daily(ticket,name):
  rows=[free(102,50)]
  for limit,count,amount,original in [(1,2,1280,'1,28 ¥'),(1,5,3280,'3,28 ¥'),(3,9,6480,'6,48 ¥'),(6,15,10000,'10 ¥'),(999,30,20000,'20 ¥')]:
   rows.append(paid(limit,amount,[(ticket,count),(102,amount)],original))
  return {'id':name,'kind':'limited','name':'Quà Hạn Giờ · '+('Black Goku' if ticket==91 else 'Goku Saiyan'),'leftResId':4,'itemResId':2,'rows':rows}
 recruit=[free(119)]
 for limit,a,b,amount,original in [(1,3,5,1280,'1,28 ¥'),(1,10,15,3280,'3,28 ¥'),(3,20,25,6480,'6,48 ¥'),(6,40,50,10000,'10 ¥'),(30,50,100,20000,'20 ¥')]:
  recruit.append(paid(limit,amount,[(120,a),(119,b),(102,amount)],original))
 stone=[free(311),paid(1,1280,[(312,3),(113,1),(22001,6)],'1,28 ¥'),paid(1,3280,[(313,2),(113,2),(21003,10)],'3,28 ¥'),paid(3,6480,[(314,1),(114,1),(120,3)],'6,48 ¥'),paid(6,10000,[(314,2),(114,2),(313,1)],'10 ¥'),paid(10,20000,[(315,1),(114,4),(313,2)],'20 ¥')]
 # These images do not distinguish randomized boxes 331–333 from visually
 # identical choice boxes 728–730. Record the ambiguity for the editor.
 artifact=[free(102,50),paid(1,1280,[(331,1),(20002,5)],'1,28 ¥'),paid(1,3280,[(331,2),(113,2)],'3,28 ¥'),paid(3,6480,[(332,1),(114,1)],'6,48 ¥'),paid(6,10000,[(332,2),(114,2)],'10 ¥'),paid(10,20000,[(333,1),(114,4)],'20 ¥')]
 companion=[free(108,6000),paid(1,1280,[(701,1),(108,50000),(113,1)],'1,28 ¥'),paid(1,3280,[(702,1),(108,150000),(113,2)],'3,28 ¥'),paid(3,6480,[(703,1),(108,300000),(114,1)],'6,48 ¥'),paid(6,10000,[(704,1),(108,500000),(114,2)],'10 ¥'),paid(10,20000,[(705,1),(108,1000000),(114,4)],'20 ¥')]
 gold=[free(341),paid(1,1280,[(342,5),(101,400000),(113,1)],'1,28 ¥'),paid(1,3280,[(342,15),(101,800000),(113,1)],'3,28 ¥'),paid(3,6480,[(342,30),(101,1500000),(114,1)],'6,48 ¥'),paid(6,10000,[(343,5),(101,2000000),(117,1)],'10 ¥'),paid(30,20000,[(343,10),(101,4000000),(117,2)],'20 ¥')]
 skill=[free(22001),paid(1,1280,[(22001,15),(341,2),(21003,1)],'1,28 ¥'),paid(1,3280,[(323,2),(341,2),(21003,8)],'3,28 ¥'),paid(3,6480,[(324,1),(342,5),(21003,15)],'6,48 ¥'),paid(6,10000,[(325,1),(342,5),(21003,20)],'10 ¥'),paid(10,20000,[(325,2),(342,10),(21003,35)],'20 ¥')]
 opening=[
  {'enabled':True,'currency':'voucher','price':799,'limit':1,'rewards':items((119,10),(102,1600),(101,160000))},
  {'enabled':True,'currency':'voucher','price':1499,'limit':1,'rewards':items((120,10),(114,5),(102,3000))},
  {'enabled':True,'currency':'voucher','price':3499,'limit':1,'rewards':items((20001,100),(117,5),(102,10000))},
 ]
 return [daily(91,'x7_daily_black'),daily(92,'x7_daily_saiyan'),{'id':'x7_recruit','kind':'offer','name':'Quà Chiêu Mộ','leftResId':4,'itemResId':1,'rows':recruit},{'id':'x7_stone','kind':'offer','name':'Shop Đá','leftResId':4,'itemResId':2,'rows':stone},{'id':'x7_artifact','kind':'offer','name':'Shop Bảo Vật','leftResId':4,'itemResId':3,'rows':artifact,'warning':'Ảnh không phân biệt rương ngẫu nhiên #331–333 và rương chọn #728–730: kiểm tra trước khi bật.'},{'id':'x7_companion','kind':'offer','name':'Shop Đồng Hành','leftResId':4,'itemResId':1,'rows':companion},{'id':'x7_gold','kind':'offer','name':'Shop Vàng','leftResId':4,'itemResId':2,'rows':gold},{'id':'x7_skill','kind':'offer','name':'Shop Chiêu Thức','leftResId':4,'itemResId':1,'rows':skill},{'id':'x7_chain7_activity','kind':'limited','name':'Lễ Hội Mở Server · 7 ngày','leftResId':4,'itemResId':2,'warning':'Mẫu shop 7 ngày dùng vé thường; kiểm tra và chỉnh thưởng, giá, giới hạn trước khi bật.','rows':opening}]

def topup_preset():
 # The first chest in the 1,000 and 10,000 screenshots is a provisional
 # choice: small screenshots do not prove the item ID. Keep the draft disabled.
 def items(*pairs):return [{'entityId':kind,'count':count,'extra':{}} for kind,count in pairs]
 tiers=[(100,items((113,1),(322,1))),(200,items((113,3),(322,1))),(500,items((120,2),(323,1),(113,2))),(1000,items((712,1),(323,1),(113,4))),(2000,items((707,1),(323,2),(114,2))),(5000,items((712,1),(324,1),(114,4))),(10000,items((701,1),(324,1),(114,5))),(20000,items((50710,100),(324,2),(117,3))),(50000,items((50550,60),(325,1),(117,5))),(100000,items((50550,100),(325,1),(117,7))),(200000,items((50550,200),(325,2),(117,10))),(500000,items((50550,500),(326,2),(117,20)))]
 return {'name':'Quà Nạp','presentation':'topup','description':'Tích lũy vé nạp đã dùng mua gói trong thời gian sự kiện. Kiểm tra rương ở mốc 1.000 và 10.000 trước khi bật.','repeat':'none','until':0,'minLevel':1,'priority':200,'requirement':{'metric':'voucher_spent','target':tiers[0][0]*100},'rewards':tiers[0][1],'extraTiers':[{'target':target*100,'rewards':loot} for target,loot in tiers[1:]]}
