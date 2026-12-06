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
    return changed


def claim_pass_daily(player):
    """Claim today's pass voucher from the lobby activity button."""
    day=player['privateDay']
    if player.get('privateVoucherPassUntil',0)<=time.time():
        raise ValueError('Pass vé ngày đã hết hạn')
    if player.get('privateVoucherPassDay')==day:
        raise ValueError('Quà vé ngày hôm nay đã nhận')
    insert(player,1,30000)
    player['privateVoucherPassDay']=day
    return {'1':30000}
