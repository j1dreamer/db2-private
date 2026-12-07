"""Per-player Dragon Ball NPC teams with gradual level, skill and gear growth."""
import copy,time
from .profile import table,character
from .inventory import entity,entities
from .progression import recalculate,learn_skills
from .rules import constants

DAY_MS=86_400_000
MAX_AGE_BONUS=.35
AGE_RAMP_DAYS=120
MAX_STAT_SCALE=1500

# Real role kind IDs from the shipped game catalogue; several characters have
# multiple forms so the available team changes as ladder difficulty increases.
HEROES=(100101,100401,100301,101101,102501,103101,102901,105501,104501,
        102201,105401,105001,104101,106501,106601,105601,105801,107601,
        107701,108301,108401,108701,108801)
GEAR_TYPES=('stone','artifact','capsule')

def player_power(player):
    roles=list(player.get('team',{}).get('roles',{}).values())
    powers=sorted((max(0,int(r.get('power',0))) for r in roles),reverse=True)
    squad=sum(powers[:5])
    return max(1,squad if squad else int(player.get('power',0)))

def age_days(player):
    created=int(player.get('ctime',int(time.time()*1000)) or 0)
    if created<10_000_000_000:created*=1000
    return max(0,(int(time.time()*1000)-created)//DAY_MS)

def _role_for(kind,slot,level,rank,age):
    row=entity(kind);role=character(kind,slot,star=min(15,1+rank//5+age//45))
    role['level']=level
    learn_skills(role)
    # Higher ladder positions unlock and train more of each hero's real skills.
    skill_level=max(1,min(15,1+rank//3+age//20))
    role['skills']={str(skill):{'kindId':skill,'level':skill_level} for skill in row['skillIds'][:min(len(row['skillIds']),1+rank//4+age//30)]}
    if role['star']>=4:
        role['awakeLevel']=min(20,max(0,rank//2+age//14))
        learn_skills(role)
        for skill in role['awakeSkills'].values():skill['level']=min(15,max(1,1+rank//5+age//30))
    # Progress the six core techniques with the hero, like player equipment.
    for item in role['equipments'].values():item['level']=max(1,min(level,1+rank*2+age//2))
    # Equip actual catalogue artifacts/capsules/stones on the slots that are
    # available at this awakening rank, so progression changes combat attrs.
    catalog=entities();cfg=constants('server.EQUIPMENTS.CONSTS')
    gear_tier=max(1,min(8,1+rank//3+age//25))
    for typ,slots_key in (('stone','STONE_ITEM_TYPES'),('artifact','ARTIFACT_ITEM_TYPES'),('capsule','CAPSULE_ITEM_TYPES')):
        choices=sorted((e for e in catalog.values() if e.get('type')==typ and int(e.get('color',0))<=gear_tier),key=lambda e:(e.get('color',0),e['kindId']))
        if not choices:continue
        slots=cfg[slots_key]
        available=[s for s in slots if role['awakeLevel']>=cfg['EQUIP_TYPE_NEED_AWAKE_LEVEL_MAP'].get(s,0)]
        for index,slot_name in enumerate(available):
            compatible=choices
            if typ=='stone':compatible=[e for e in choices if e.get('equipmentType')==slot_name]
            if not compatible:continue
            item=copy.deepcopy(compatible[(rank+age+index)%len(compatible)])
            item={'kindId':item['kindId'],'count':1}
            if typ=='artifact':item['star']=max(1,min(5,1+rank//5+age//40))
            if typ=='capsule':
                from .inventory import capsule_skills
                item['skillInfo']=capsule_skills(item['kindId'])
                cap=min(15,1+rank//4+age//15)
                attr_levels=constants('server.CAPSULE.CONSTS.ATTR_VALUES_MAP')
                for key,skill in item['skillInfo'].items():skill['level']=min(cap,len(attr_levels[key]))
            role['equipments'][slot_name]=item
    role['idx']=slot
    shell={'id':-rank,'level':level,'team':{'roles':{str(slot):role}},'guildSkill':{'attr':{}},'friendshipUnlockMap':{},'friendshipLevelMap':{}}
    # Recalculate uses team-level defaults; isolate a safe minimal team shell.
    shell['team'].update(friendshipAttr={},titleAttr={})
    try:recalculate(shell,role)
    except (KeyError,IndexError,TypeError,ValueError):
        # Templates may lack optional item subfields. Core level and skills are
        # still represented, with the shipped robot base attributes retained.
        pass
    return role

def build_team(rank,player=None):
    robot=next(r for r in table('robot')if r['miniRange']<=rank<=r['maxRange'])
    player=player or {'level':robot['level'],'ctime':int(time.time()*1000)-max(0,rank-1)*DAY_MS,'team':{'roles':{}},'power':1}
    age=age_days(player)
    level=min(max(1,int(player.get('level',robot['level']))),robot['level']+age//7)
    roster_count=min(5,3+rank//8+age//30)
    roles={}
    for slot in range(1,roster_count+1):
        kind=HEROES[(rank*3+slot*5-1)%len(HEROES)]
        roles[str(slot)]=_role_for(kind,slot,level,rank,age)
    power=sum(int(r.get('power',0))for r in roles.values())
    first=roles['1']
    return {'id':-rank,'userId':None,'name':'Chiến binh '+str(rank),'level':level,'serverId':1,'photoInfo':{'photoImgId':entity(first['kindId'])['imgId'],'shipImgId':900},'power':power,'team':{'roles':roles,'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'items':{}},'arena':{'defenseTeamIndexs':list(roles),'defenseShipIndexs':[]}}

def adapt(bot,player,rank,max_rank=20,base_ratio=.55,top_ratio=1.20,target_power=None):
    """Keep roster progression visible while matching configured PvP difficulty."""
    fresh=build_team(rank,player)
    # Keep ladder identity but refresh old seeded single-hero snapshots in place.
    bot.update({k:v for k,v in fresh.items() if k not in ('id','userId')})
    bot['id']=bot.get('id',-rank)
    roles=list(bot.get('team',{}).get('roles',{}).values())
    base_power=sum(max(0,int(r.get('power',0)))for r in roles)
    if not roles or base_power<=0:return bot
    rank=max(1,min(int(rank),max(1,int(max_rank))))
    rank_progress=(rank-1)/max(1,int(max_rank)-1)
    rank_ratio=top_ratio-(top_ratio-base_ratio)*rank_progress
    age_bonus=min(MAX_AGE_BONUS,age_days(player)*MAX_AGE_BONUS/AGE_RAMP_DAYS)
    target=max(1,int(target_power))if target_power is not None else player_power(player)
    target*=rank_ratio*(1+age_bonus)
    scale=max(.05,min(MAX_STAT_SCALE,target/base_power))
    for role in roles:
        for field in ('attr','initAttr'):
            attrs=role.get(field)
            if isinstance(attrs,dict):
                for stat in ('hp','atk','def','mdef'):
                    if stat in attrs:attrs[stat]=max(1,round(attrs[stat]*scale))
        role['power']=max(1,round(role.get('power',1)*scale))
    bot['power']=sum(int(r.get('power',0))for r in roles)
    return bot
