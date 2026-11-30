"""Private 3701–5000 extension, reusing the last 100 original enemy layouts.

These are authored rules, not X7 data. No original rows or enemy stats change.
"""
import copy
FIRST=3701
LAST=5000
TEMPLATE_FIRST=3601
TEMPLATE_COUNT=100

def extend(rows):
 original={r['no']:r for r in rows if r.get('bmapId')==401 and isinstance(r.get('no'),int)}
 ids={r['kindId'] for r in rows}
 if any(n not in original for n in range(TEMPLATE_FIRST,TEMPLATE_FIRST+TEMPLATE_COUNT)):raise ValueError('Thiếu mẫu tầng Xà Đạo')
 if any(40000+n in ids for n in range(FIRST,LAST+1)):raise ValueError('Trùng mã tầng Xà Đạo mở rộng')
 for number in range(FIRST,LAST+1):
  base=original[TEMPLATE_FIRST+(number-FIRST)%TEMPLATE_COUNT];row=copy.deepcopy(base);row.update(kindId=40000+number,no=number,coin=371900+100*(number-3700));rows.append(row)
 return rows
