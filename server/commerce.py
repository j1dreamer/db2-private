"""Explicit private gem/voucher offers and source-compatible exchange catalogs.

These are in-game exchanges. They do not confirm payments or raise topUpMoney.
All prices, limits and offers in this module are documented private rules.
"""
import copy,datetime,time
from .state import fingerprint
from .state import integer,snapshot,delta,consume,stack_count
from .adventure import grant
from .item_actions import description
from .inventory import voucher_expiry
ROUTES={'logic.playerHandler.'+a for a in ('topUpGoodsList','buyGemGoods','costTopUpPoint','costTopUpPoint2','exchangeBuy','exchange2Buy','exchange4Buy','spWishExchangeBuy','exchange')}
GOODS={
 1:{'name':'Vé thường ×1','cost':300,'point':3,'rewards':'119x1,2x1','limit':1},
 2:{'name':'Vé cao cấp ×1','cost':600,'point':6,'rewards':'120x1,2x1','limit':1},
 3:{'name':'Nước luyện tập ×20','cost':200,'point':2,'rewards':'20001x20','limit':5},
 4:{'name':'Vé vòng quay ×1','cost':100,'point':1,'rewards':'88x1','limit':8},
 5:{'name':'Xúc xắc thường ×1','cost':50,'point':1,'rewards':'94x1','limit':20},
 6:{'name':'Xúc xắc vàng ×1','cost':100,'point':2,'rewards':'95x1','limit':5},
}
# Private Gem cards fill the original client's mandatory week/month/year tabs.
CARDS={901:('weekCardExpire','isWeekCard',7,25),902:('monthCardExpire','isMonthCard',30,50),903:('bigMonthCardExpire','isBigMonthCard',30,100),904:('yearCardExpire','isYearCard',365,150)}
for ident,(field,flag,days,daily)in CARDS.items():GOODS[ident]={'name':'Thẻ Gem riêng · '+str(days)+' ngày','cost':days*daily,'point':days*daily,'rewards':'102x1','limit':1}

# Independent weekly offers paid with Xu Rồng Thần (121).
DRAGON_RESOURCE_OFFERS=[
 {'id':90090,'getDesc':'86x100','needDesc':'121x60','maxBuyTimes':10},
 {'id':90091,'getDesc':'87x100','needDesc':'121x50','maxBuyTimes':10},
 {'id':90092,'getDesc':'352x1','needDesc':'121x20','maxBuyTimes':10},
 {'id':90093,'getDesc':'85x1','needDesc':'121x60','maxBuyTimes':5},
 {'id':90094,'getDesc':'60007x200','needDesc':'121x10','maxBuyTimes':100},
 {'id':90095,'getDesc':'60004x1','needDesc':'121x100','maxBuyTimes':5},
 {'id':90096,'getDesc':'60003x1','needDesc':'121x30','maxBuyTimes':5},
 {'id':90097,'getDesc':'731x1','needDesc':'121x40','maxBuyTimes':5},
 {'id':90098,'getDesc':'351_id_90000010x1','needDesc':'121x20','maxBuyTimes':10},
]
EXCHANGES={
 'exchange':{'enabled':False,'moneyId':113,'list':[{'id':1,'entityId':20001,'count':5,'price':1,'maxBuyTimes':10,'extra':{}}]},
 'exchange2':{'list':[{'id':1,'getDesc':'120x1','needDesc':'119x5','maxBuyTimes':1}]},
 'privateTicketExchange':{'name':'Đổi vé quay','limitPeriod':'weekly','list':[{'id':90000+i,'getDesc':str(item)+'x'+str(count),'needDesc':'121x'+str(price),'maxBuyTimes':limit} for i,(item,count,price,limit) in enumerate(((119,10,10,100),(120,10,10,100),(91,10,10,100),(92,10,10,100),(61003,10,10,100)),1)]+copy.deepcopy(DRAGON_RESOURCE_OFFERS)},
 'privateResourceExchange':{'name':'Đổi tài nguyên','limitPeriod':'weekly','list':[{'id':90100+i,'getDesc':str(item)+'x'+str(count),'needDesc':'124x'+str(price),'maxBuyTimes':limit} for i,(item,count,price,limit) in enumerate(((20001,100,5,100),(21001,100,5,100),(61001,100,10,100),(354,10,10,100),(39,10,20,100)),1)]+[{'id':90150,'getDesc':'2x1000','needDesc':'125x1,145x1,151x1','maxBuyTimes':25},{'id':90151,'getDesc':'1x1000','needDesc':'157x1','maxBuyTimes':25},{'id':90152,'getDesc':'2x1000','needDesc':'1x2500','maxBuyTimes':100}]},
 'exchange4':{'moneyId':105,'list':[{'id':1,'entityId':23001,'count':10,'price':100,'maxBuyTimes':5,'extra':{}}]},
 'spWishExchange':{'moneyId':116,'list':[{'id':1,'entityId':120,'count':1,'price':100,'maxBuyTimes':3,'extra':{}}]},
 'privateRuins':{'moneyId':93,'exchangeId':2,'name':'Ancient Ruins Exchange','limitPeriod':'event','isDreamExchange':True,'priority':20,'enabled':True,'list':[{'id':i,'entityId':k,'count':count,'price':price,'maxBuyTimes':limit,'extra':{}}for i,k,count,price,limit in ((2,724,1,200,10),(4,60005,1,150,5),(5,60006,1,666,3),(6,60007,2000,100,20))]},
 'privateGuild':{'moneyId':107,'exchangeId':1,'name':'Vật phẩm bang','isDreamExchange':True,'priority':10,'list':[{'id':1,'entityId':21001,'count':5,'price':100,'maxBuyTimes':5,'extra':{}}]},
}

def stamp_bounds():
    now=datetime.datetime.fromtimestamp(time.time(),datetime.timezone(datetime.timedelta(hours=7)));start=now.replace(hour=0,minute=0,second=0,microsecond=0);return int(start.timestamp()*1000),int((start+datetime.timedelta(days=1)).timestamp()*1000)

def catalog(p,store=None):
    counters=p.get('privateCommerce',{}).get('counts',{});result={}
    from .economy import goods,active
    for ident,offer in goods(store).items():
        if not active(offer)and ident not in CARDS:continue
        used=counters.get('goods:'+str(ident),0);result[str(ident)]={'id':ident,'name':offer['name'],'price':offer['cost'],'privateCostGem':offer['cost'] if offer.get('allowGem',True) else 0,'needPoint':offer['point'],'imgId':ident,'show':str(offer['cost'])+' Gem' if offer.get('allowGem',True) else str(offer['point'])+' vé','gem':0,'gift':0,'firstGiftRate':0,'isFirstDouble':False,'priceRate':1,'isRecommend':False,'isMonthCard':False,'isBigMonthCard':False,'isYearCard':False,'isWeekCard':False,'dailyGem':0,'point':False,'privateEnabled':active(offer),'desc':(('Đổi bằng gem/phiếu' if offer.get('allowGem',True) else 'Chỉ đổi bằng phiếu')+' trong game. Còn lại hôm nay: '+str(max(0,offer['limit']-used)))if active(offer)else'Gói đang đóng hoặc ngoài thời gian chạy'}
    for ident,(field,flag,days,daily)in CARDS.items():
        if str(ident)in result:result[str(ident)].update({flag:1,'gem':1,'dailyGem':daily})
    if store is not None:
        from .offer_shops import catalog as offer_catalog
        result.update(offer_catalog(store,p))
    return result

def exchange_counts(p,name,config,ident):
    if config.get('limitPeriod')=='weekly':
        now=datetime.datetime.fromtimestamp(time.time(),datetime.timezone(datetime.timedelta(hours=7)))
        monday=(now-datetime.timedelta(days=now.weekday())).date().isoformat()
        return p['privateCommerce'].setdefault('weeklyCounts',{}).setdefault(monday,{}),name+':'+str(ident)
    if config.get('limitPeriod','daily')=='event':
        from .liveops import window
        period=name+':'+('banner:'+config['privateBannerId'] if config.get('privateBannerId') else str(window(config)['start']));return p['privateCommerce'].setdefault('eventCounts',{}).setdefault(period,{}),str(ident)
    return p['privateCommerce']['counts'],name+':'+str(ident)

def refresh(p,store=None):
    import json
    before=fingerprint(p);private=p.setdefault('privateCommerce',{})
    from .gameplay import pool_role_ids
    from .gacha_rotation import entries as current_pool_entries,config as rotation_config,state as rotation_state
    pools={};rotations={}
    for pool in (102,202,203,204):
        custom=current_pool_entries(store,pool)
        pools[str(pool)]=pool_role_ids(pool,custom)
        cfg=rotation_config(store,pool);status=rotation_state(store,pool)
        rotations[str(pool)]={'enabled':cfg['enabled'],'active':status['active'],'nextAt':status['nextAt'],'end':cfg['end']}
    p['extra']['privateGachaPools']=pools
    p['extra']['privateGachaRotation']=rotations
    today=p.get('privateDay')or datetime.datetime.fromtimestamp(time.time(),datetime.timezone(datetime.timedelta(hours=7))).date().isoformat()
    if private.get('day')!=today:private.update(day=today,counts={})
    for field,flag,days,daily in CARDS.values():p.setdefault(field,0)
    p.setdefault('buyGoodsTimesMap',{});p['extra']['goodsList']=catalog(p,store);start,end=stamp_bounds()
    from .economy import exchanges,active
    exchange_configs=exchanges(store)
    for name,config in exchange_configs.items():
        if name=='exchange' and not active(config):
            p['activity']['exchange']=None
            continue
        value=copy.deepcopy(config);value.update(start_time=start,end_time=end)
        if config.get('limitPeriod')=='weekly' and 'start' not in config:
            now=datetime.datetime.fromtimestamp(time.time(),datetime.timezone(datetime.timedelta(hours=7)))
            week_start=(now-datetime.timedelta(days=now.weekday())).replace(hour=0,minute=0,second=0,microsecond=0)
            value.update(start_time=int(week_start.timestamp()*1000),end_time=int((week_start+datetime.timedelta(days=7)).timestamp()*1000))
        if 'start'in config:
            from .liveops import window
            w=window(config);value.update(start_time=w['start']*1000,end_time=w['end']*1000)
        if not active(config):value.update(start_time=0,end_time=1)
        if name=='privateRuins' and not active(config):value['isDreamExchange']=False
        # Guild exchange has its own entry point. Never present it as the
        # Dreamland exchange when the ruins shop is disabled or unlinked.
        if name=='privateGuild':value['isDreamExchange']=False
        value.setdefault('name',name);value.setdefault('desc','Vật phẩm đổi trong server riêng');value.setdefault('resId',126);value.setdefault('priority',300)
        for row in value['list']:
            counts,entry=exchange_counts(p,name,config,row['id']);row['buyTimes']=counts.get(entry,0)
        if name in ('privateTicketExchange','privateResourceExchange'):
            if active(config):
                target=p['activity']['exchange2'];target['list'].extend(value['list']);target['start_time']=value['start_time'];target['end_time']=value['end_time']
        elif name in ('privateGuild','privateRuins'):p['activity'].setdefault('exchangeMap',{})[str(config['exchangeId'])]=value
        else:p['activity'][name]=value
    # Legacy daily vouchers get their first server expiry at the next midnight.
    for item in p['bag']['items'].values():
        if item['kindId']==1 and not item.get('expireTime'):item['expireTime']=voucher_expiry(p)
    p['topUpPoint']=stack_count(p,2)
    return before!=fingerprint(p)

def purchase(p,action,args,store=None):
    from .economy import goods,active
    ident=integer(args.get('id')if action=='buyGemGoods'else args.get('goodsId'),'Mã gói',1);offer=goods(store).get(ident)
    if not offer or not active(offer):raise ValueError('Gói riêng không tồn tại hoặc ngoài thời gian chạy')
    key='goods:'+str(ident);used=p['privateCommerce']['counts'].get(key,0)
    if used>=offer['limit']:raise ValueError('Gói đã hết lượt trong ngày')
    if action=='buyGemGoods':
        if not offer.get('allowGem',True):raise ValueError('Gói này chỉ đổi bằng vé')
        if integer(args.get('costGem'),'Giá gem',1)!=offer['cost']:raise ValueError('Giá gem không khớp catalog server')
        consume(p,102,offer['cost'])
    else:
        if action=='costTopUpPoint2':raise ValueError('Vé giới hạn chỉ dùng để đổi vé thường')
        currencies=(2,);required=offer['point']
        if sum(stack_count(p,kind)for kind in currencies)<required:raise ValueError('Không đủ phiếu riêng còn hạn')
        for kind in currencies:
            n=min(required,stack_count(p,kind));consume(p,kind,n);required-=n
    if ident in CARDS:
        field,flag,days,daily=CARDS[ident];p[field]=max(p.get(field,0),int(time.time()*1000))+days*86400000
    rewards=grant(p,description(offer['rewards']));p['privateCommerce']['counts'][key]=used+1;p['buyGoodsTimesMap'][str(ident)]=p['buyGoodsTimesMap'].get(str(ident),0)+1
    return rewards

def exchange(p,action,args,store=None):
    if action=='exchange':
        group=integer(args.get('exchangeId'),'Nhóm đổi',1,2);name={1:'privateGuild',2:'privateRuins'}[group]
    else:
        name={'exchangeBuy':'exchange','exchange2Buy':'exchange2','exchange4Buy':'exchange4','spWishExchangeBuy':'spWishExchange'}[action]
        if action=='exchange2Buy':
            requested=integer(args.get('id'),'Mã vật phẩm đổi',1)
            if 90001<=requested<=90100:name='privateTicketExchange'
            elif 90101<=requested<=90200:name='privateResourceExchange'
    from .economy import exchanges,active
    config=exchanges(store)[name]
    if not active(config):raise ValueError('Quầy đổi đang đóng hoặc ngoài thời gian chạy')
    ident=integer(args.get('id'),'Mã vật phẩm đổi',1);row=next((r for r in config['list']if r['id']==ident),None)
    if not row:raise ValueError('Vật phẩm đổi không tồn tại')
    if name=='privateGuild'and not p.get('guildId'):raise ValueError('Đổi vật phẩm bang cần gia nhập bang')
    counts,key=exchange_counts(p,name,config,ident);used=counts.get(key,0)
    if used>=row['maxBuyTimes']:raise ValueError('Đã hết lượt đổi trong kỳ')
    if name in ('exchange2','privateTicketExchange','privateResourceExchange'):
        costs=description(row['needDesc']);rewards=description(row['getDesc'])
    else:costs=[{'entityId':config['moneyId'],'count':row['price']}];rewards=[{'entityId':row['entityId'],'count':row['count'],'extra':row['extra']}]
    if any(c['entityId']==1 for c in costs) and (len(rewards)!=1 or rewards[0]['entityId']!=2):raise ValueError('Vé giới hạn chỉ dùng để đổi vé thường')
    for cost in costs:consume(p,cost['entityId'],cost['count'])
    result=grant(p,rewards);counts[key]=used+1;return result

def handle(store,account,route,args):
    if route not in ROUTES:raise ValueError('Đổi vật phẩm không tồn tại')
    action=route.rsplit('.',1)[-1]
    with store.transaction():
        p=store.player(account);before=snapshot(p);temp={'privateLocalPurchase':True}
        if action in ('buyGemGoods','costTopUpPoint','costTopUpPoint2'):
            ident=args.get('id')if action=='buyGemGoods'else args.get('goodsId')
            voucher_cost=p['extra']['goodsList'].get(str(ident),{}).get('needPoint',0) if action in ('costTopUpPoint','costTopUpPoint2') else 0
            if str(ident)in p['extra']['goodsList']and p['extra']['goodsList'][str(ident)].get('spBannerId'):
                from .sp_events import purchase as sp_purchase
                temp['entityCountMap']=sp_purchase(store,p,action,args)
            elif p['extra']['goodsList'].get(str(ident),{}).get('privateOfferShopId'):
                from .offer_shops import purchase as offer_purchase
                temp['entityCountMap']=offer_purchase(store,p,action,args)
            else:temp['entityCountMap']=purchase(p,action,args,store)
            if voucher_cost:store.record_event_metric(p['id'],'voucher_spent',voucher_cost)
        elif action!='topUpGoodsList':temp['entityCountMap']=exchange(p,action,args,store)
        refresh(p,store)
        from .activities import refresh as refresh_activities
        refresh_activities(store,p);store.save(p)
        if action!='topUpGoodsList':store.audit('private_exchange',{'player':p['id'],'route':route,'id':args.get('id',args.get('goodsId'))})
        result=delta(before,p,route,temp);result['extra']={**result.get('extra',{}),'goodsList':p['extra']['goodsList']};return result
