"""Authored extension: gradual growth and a peak every ten floors."""
import copy
FIRST=3701
LAST=5000
TEMPLATE=3700
MOB_BASE=90000000

def extend(rows):
 original=next((r for r in rows if r.get('bmapId')==401 and r.get('no')==TEMPLATE),None)
 if original is None:raise ValueError('Thiếu mẫu tầng Xà Đạo')
 ids={r['kindId'] for r in rows}
 if any(40000+n in ids for n in range(FIRST,LAST+1)):raise ValueError('Trùng mã tầng Xà Đạo mở rộng')
 for number in range(FIRST,LAST+1):
  row=copy.deepcopy(original);row.update(kindId=40000+number,no=number,coin=371900+100*(number-3700))
  for zone in (1,2):row['mobZone'+str(zone)]=[MOB_BASE+number*100+zone*10+i for i in range(1,len(original['mobZone'+str(zone)])+1)]
  row['showMobIds']=row['mobZone2'][:];row['showBossId']=row['mobZone2'][-1];rows.append(row)
 return rows
