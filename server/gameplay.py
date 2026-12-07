"""Private-server economy; shipped drop tables are inputs, not original server code."""
import json,secrets,time
from functools import lru_cache
from .profile import table

@lru_cache(None)
def rows(name):return table(name)

def choose(entries):
    total=sum(max(0,int(r['weight'])) for r in entries)
    if total<=0:raise ValueError('Pool không có trọng số hợp lệ')
    n=secrets.randbelow(total)
    for r in entries:
        n-=max(0,int(r['weight']))
        if n<0:return r
    raise ValueError('Pool không hợp lệ')

def drops(class_id,depth=0,multiplier=1):
    if depth>12:raise ValueError('Drop reference cycle')
    groups={}
    for row in rows('drop'):
        if row['classId']==class_id:groups.setdefault(row['groupId'],[]).append(row)
    if not groups:raise ValueError('Pool không tồn tại')
    result=[]
    for entries in groups.values():
        row=choose(entries)
        # Many role/soul leaves use zero while their parent reference supplies
        # the quantity (e.g. gacha 102 -> 10403). Our private policy inherits
        # that quantity; a direct zero leaf defaults to one, never an empty draw.
        if row['count']<0:raise ValueError('Negative drop quantity')
        quantity=(row['count']or 1)*multiplier
        if row['refClassId']:
            result.extend(drops(row['refClassId'],depth+1,quantity))
        elif row['entityId']:
            result.append({'entityId':row['entityId'],'count':quantity,'extra':row['extra'] if isinstance(row['extra'],dict) else {}})
    return result

def add_reward(player,reward):
    entity=int(reward['entityId']);count=int(reward['count'])
    if count<1:raise ValueError('Invalid reward count')
    if entity==100:
        from .adventure import add_experience
        add_experience(player,count);return {str(entity):count}
    if entity==99:player['actionPoint']+=count;return {str(entity):count}
    if entity==98:
        vip=player['vip'];vip['topUpGem']=vip.get('topUpGem',0)+count;levels={r['level']:r for r in rows('vip')}
        while vip['level']<max(levels) and vip['topUpGem']>=levels[vip['level']]['nextLevelTopUpGem']:vip['level']+=1
        player['timesMaxMap']['skillPoint']=5+levels[vip['level']]['increaseSkillPointMax']
        return {str(entity):count}
    if entity==102:player['gem']+=count;return {str(entity):count}
    if entity==101:player['coin']+=count;return {str(entity):count}
    role=next((r for r in rows('role') if r['kindId']==entity),None)
    if role:
        if count!=1:raise ValueError('Multiple role reward not supported')
        owned=next((r for r in player['team']['roles'].values() if next(x['classId']for x in rows('role')if x['kindId']==r['kindId'])==role['classId']),None)
        if owned:
            soul=next(r for r in rows('soul') if r['classId']==role['classId'])
            from .rules import constants
            equivalents=constants('server.ROLE.CONSTS.EQUIVALENT_SOULS');star=int(reward.get('extra',{}).get('star',1))
            quantity=equivalents[star] if 0<=star<len(equivalents) else 0
            return add_reward(player,{'entityId':soul['kindId'],'count':quantity,'extra':{}}) if quantity else {}
        from .profile import character
        idx=max([int(k) for k in player['team']['roles']]+[0])+1
        player['team']['roles'][str(idx)]=character(entity,idx,int(reward['extra'].get('star',1)))
        from .progression import learn_skills,recalculate
        created=player['team']['roles'][str(idx)];learn_skills(created);recalculate(player,created)
        return {str(entity):count}
    from .inventory import insert
    insert(player,entity,count,reward.get('extra',{}))
    if entity in(1,2):
        from .state import stack_count
        player['topUpPoint']=stack_count(player,2)
    return {str(entity)+('_id_'+str(reward['extra']['id']) if entity==351 and reward.get('extra',{}).get('id') in (90000010,90000020,90000030) else ''):count}

def point_default():return {'normalTimes':0,'advancedTimes':0,'dailyNormalUseGemTimes':0,'selectAdvancedIdx':0,'advancedLuck':0,'advancedLuckClassId':1,'advancedSpecialInfo':None}

def pool_role_ids(pool,overrides):
    """List heroes reachable through the active pool; do not infer odds."""
    role_ids={r['kindId'] for r in rows('role')}
    if overrides:return sorted({r['entityId'] for r in overrides if r['weight']>0 and r['entityId'] in role_ids})
    found=set();visited=set()
    def visit(class_id):
        if class_id in visited:return
        visited.add(class_id)
        for row in rows('drop'):
            if row['classId']!=class_id or row['weight']<=0:continue
            if row['refClassId']:visit(row['refClassId'])
            elif row['entityId'] in role_ids:found.add(row['entityId'])
    visit(pool)
    visit(101 if pool==102 else 201)
    return sorted(found)

def draw(store,account,mode,count):
    if mode not in ('normal','advanced') or count not in (1,10,100):raise ValueError('Invalid draw')
    with store.transaction():
        player=store.player(account)
        if not player:raise ValueError('Chưa có nhân vật')
        before_items=json.loads(json.dumps(player['bag']['items']));before_roles=set(player['team']['roles'])
        point=player.setdefault('point',point_default());ticket=119 if mode=='normal' else 120
        from .state import stack_count,consume
        items=player['bag']['items'];available=stack_count(player,ticket)
        if available>=count:
            consume(player,ticket,count)
        elif mode=='normal':
            cost=300 if count==1 else 2700*(count//10)
            if player['gem']<cost:raise ValueError('Không đủ gem hoặc vé')
            player['gem']-=cost;player['costGem']+=cost;point['dailyNormalUseGemTimes']+=count
        else:raise ValueError('Không đủ vé cao cấp')
        previous=point[mode+'Times'];pool=102 if mode=='normal' else [202,203,204][point['selectAdvancedIdx']]
        from .gacha_rotation import entries as current_pool_entries
        overrides=current_pool_entries(store,pool)
        from . import summon_wish
        from . import wish_rotation
        wish=wish_rotation.effective(store,player) if mode=='advanced' else None
        wish=wish if wish and wish['enabled'] and wish['classes'] else None
        target=summon_wish.role_map().get(point.get('advancedLuckClassId')) if wish else None
        if wish and not target:raise ValueError('Tướng Cầu Nguyện không hợp lệ')
        rewards=[]
        for i in range(count):
            if wish and summon_wish.decide(wish,point['advancedLuck']):
                rewards.append({'entityId':target,'count':1,'extra':{'star':3}})
                point['advancedLuck']=0
                continue
            if overrides:
                from .gacha_rotation import base_entries
                from .rules import constants
                limit=constants('server.POINT.CONSTS.'+mode.upper()+'_MUST_STAR3_TIMES')
                choices=overrides
                if (previous+i+1)%limit==0:
                    # Keep the standard pity cadence for custom pools too. The
                    # first hero slot is the single rotating/pity slot.
                    roles={r['kindId'] for r in rows('role')}
                    first_role=next((r for r in base_entries(store,pool) if r['entityId'] in roles),None) or next((r for r in overrides if r['entityId'] in roles),None)
                    if first_role:
                        from .gacha_rotation import state as rotation_state
                        current=rotation_state(store,pool).get('current')
                        target=current if current else first_role
                        guaranteed=next((r for r in overrides if r['entityId']==target['entityId']),target)
                        item=dict(guaranteed);item['extra']={'star':3}
                        rewards.append(item)
                        continue
                if mode=='advanced' and not base_entries(store,pool) and (previous+i+1)%limit==0:
                    roles={r['kindId'] for r in rows('role')};choices=[r for r in overrides if r['entityId'] in roles] or overrides
                item=dict(choose(choices));item.pop('weight',None);rewards.append(item)
            else:
                from .rules import constants
                limit=constants('server.POINT.CONSTS.'+mode.upper()+'_MUST_STAR3_TIMES')
                if (previous+i+1)%limit==0:
                    # Every twentieth built-in draw uses the shipped 3-star
                    # branch. Admin-defined pools explicitly keep their rules.
                    branch=next(r['refClassId']for r in rows('drop')if r['classId']==pool and r['refClassId']and any(x['classId']==r['refClassId']and isinstance(x['extra'],dict)and x['extra'].get('star',0)>=3 for x in rows('drop')))
                    rewards.extend(drops(branch))
                else:rewards.extend(drops((101 if mode=='normal' else 201) if previous+i==0 else pool))
            if wish:
                # Normal pool hits also satisfy the wish; do not hide or discard them.
                classes={r['kindId']:r['classId'] for r in rows('role')}
                got=any(classes.get(r['entityId'])==point['advancedLuckClassId'] for r in rewards[-1:])
                point['advancedLuck']=0 if got else min(point['advancedLuck']+1,wish['maxLuck']-1)
        entity_map={}
        for reward in rewards:
            granted=add_reward(player,reward)
            for key,value in granted.items():entity_map[key]=entity_map.get(key,0)+value
        point[mode+'Times']+=count
        if wish:summon_wish.refresh(store,player)
        store.save(player);store.audit('gacha',{'player':player['id'],'mode':mode,'count':count,'rewards':rewards})
        item_delta={key:player['bag']['items'].get(key) for key in set(before_items)|set(player['bag']['items']) if before_items.get(key)!=player['bag']['items'].get(key)}
        role_delta={key:value for key,value in player['team']['roles'].items() if key not in before_roles}
        return {'code':200,**{key:player[key] for key in ('gem','coin','costGem','point')},'bag':{'items':item_delta,'lastIdx':player['bag']['lastIdx']},'team':{'roles':role_delta},'_temp':{'route':'logic.pointHandler.'+mode,'dropList':rewards,'entityCountMap':entity_map}}

def claim_events(store,account,names,indices):
    from .activities import claim_batch
    return claim_batch(store,account,names,indices)

def validate_pool_entry(body):
    pool=int(body['pool']);entity=int(body['entity']);weight=int(body['weight']);count=int(body['count']);star=int(body.get('star',1))
    if pool not in (102,202,203,204) or not 1<=weight<=10**9 or not 1<=count<=10**6 or not 1<=star<=7:raise ValueError('Thông số pool không hợp lệ')
    role=any(r['kindId']==entity for r in rows('role'))
    if pool in (202,203,204) and not role:raise ValueError('Pool Gacha Rồng Thần cao cấp chỉ nhận tướng')
    if not role and not any(r['kindId']==entity for name in ('entity','entityExt') for r in rows(name)):raise ValueError('Vật phẩm không tồn tại')
    if role and count!=1:raise ValueError('Tướng phải có số lượng 1')
    return pool,{'entityId':entity,'weight':weight,'count':count,'extra':{'star':star} if role else {}}

def select_pool(store,account,action,args):
    with store.transaction():
        p=store.player(account)
        if not p:raise ValueError('Chưa có nhân vật')
        point=p.setdefault('point',point_default())
        if action=='switchAdvancedPool':
            index=args.get('idx')
            if type(index) is not int or index not in (0,1,2):raise ValueError('Pool không hợp lệ')
            if index!=point['selectAdvancedIdx']:
                if p['gem']<300:raise ValueError('Không đủ gem')
                p['gem']-=300;p['costGem']+=300;point['selectAdvancedIdx']=index
        elif action=='selectWishClassId':
            value=args.get('classId')
            from . import summon_wish
            from . import wish_rotation
            wish=wish_rotation.effective(store,p)
            if not wish['enabled'] or type(value) is not int or value not in wish['classes']:raise ValueError('Tướng Cầu Nguyện không hợp lệ')
            point['advancedLuckClassId']=value
        else:raise ValueError('Thao tác không hợp lệ')
        from . import summon_wish
        summon_wish.refresh(store,p)
        store.save(p);store.audit(action,{'player':p['id'],**args})
        return {'code':200,'gem':p['gem'],'costGem':p['costGem'],'point':point,'_temp':{'route':'logic.pointHandler.'+action}}

def rename_player(store,account,name):
    """Client sends only name; infer the tutorial's first rename from saved state."""
    if not isinstance(name,str) or not name.strip() or not name.isprintable() or '<' in name or '>' in name:
        raise ValueError('Tên không hợp lệ')
    name=name.strip()
    # Cocos EditBox/JS limits use UTF-16 code units (this client displays 10).
    if len(name.encode('utf-16-le',errors='surrogatepass'))//2>10:
        raise ValueError('Tên tối đa 10 ký tự')
    with store.transaction():
        p=store.player(account)
        if not p:raise ValueError('Chưa có nhân vật')
        if name==p['userName']:raise ValueError('Chọn tên đội khác tên tài khoản để hoàn tất hướng dẫn')
        route='logic.playerHandler.rename'
        if name==p['name']:
            return {'code':200,'name':p['name'],'gem':p['gem'],'costGem':p['costGem'],'_temp':{'route':route}}
        for row in store.db.execute('SELECT id,data FROM players WHERE id<>?',(p['id'],)):
            if json.loads(row['data']).get('name','').casefold()==name.casefold():
                raise ValueError('Tên đội đã được sử dụng')
        count=p.get('privateRenameCount',0 if p['name']==p['userName'] else 1)
        cost=0 if count==0 else 100  # recovered PLAYER.CONSTS.RE_NAME_COST_GEM
        if p['gem']<cost:raise ValueError('Đổi tên cần 100 gem')
        p['gem']-=cost;p['costGem']+=cost;p['name']=name;p['privateRenameCount']=count+1
        store.save(p);store.audit('rename',{'player':p['id'],'cost':cost})
        return {'code':200,'name':name,'gem':p['gem'],'costGem':p['costGem'],'_temp':{'route':route}}
