"""Daily expiring vouchers, awarded at most once per Vietnamese calendar day."""
import time
from .inventory import insert

def refresh(player):
    day=player['privateDay']
    changed=False
    if player.get('privateDailyVoucherDay')!=day:
        insert(player,1,20000)
        player['privateDailyVoucherDay']=day
        changed=True
    if player.get('privateVoucherPassUntil',0)>time.time() and player.get('privateVoucherPassDay')!=day:
        insert(player,1,30000)
        player['privateVoucherPassDay']=day
        changed=True
    return changed
