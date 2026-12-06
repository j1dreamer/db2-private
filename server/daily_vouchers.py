"""Daily expiring vouchers delivered as system mail once per Vietnamese day."""
import secrets
import time
from .inventory import voucher_expiry

def _send_voucher_mail(player,store,title,body,count):
    mail={
        '_id':secrets.token_hex(12),
        'senderId':0,
        'senderName':'Hệ thống',
        'title':title,
        'body':body,
        'status':1,
        'isSys':True,
        'dropList':[{'entityId':1,'count':count,'extra':{'expireTime':voucher_expiry(player)}}],
        'ctime':int(time.time()*1000),
    }
    player.setdefault('extra',{}).setdefault('mails',[]).append(mail)
    if store is not None:
        store.notify(player['userId'],'onNewMail',{'mail':mail})

def refresh(player,store=None):
    """Send the daily 20,000 vouchers and, while active, the pass 30,000."""
    day=player['privateDay']
    changed=False
    if player.get('privateDailyVoucherDay')!=day:
        _send_voucher_mail(
            player,store,'Quà vé ngày',
            'Bạn nhận được 20.000 Phiếu nạp có hạn. Mở thư để nhận. Vé giới hạn chỉ dùng đổi thành Phiếu nạp thường tại Quầy Đổi giới hạn.',
            20000,
        )
        player['privateDailyVoucherDay']=day
        changed=True
    if player.get('privateVoucherPassUntil',0)>time.time() and player.get('privateVoucherPassDay')!=day:
        _send_voucher_mail(
            player,store,'Quà Pass vé ngày',
            'Pass đang hoạt động: bạn nhận thêm 30.000 Phiếu nạp có hạn hôm nay. Mở thư để nhận. Vé giới hạn chỉ dùng đổi thành Phiếu nạp thường tại Quầy Đổi giới hạn.',
            30000,
        )
        player['privateVoucherPassDay']=day
        changed=True
    return changed
