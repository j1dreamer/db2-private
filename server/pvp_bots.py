"""Per-player Dragon Ball NPC teams with gradual level, skill and gear growth."""
import copy,json,time
from .profile import table,character
from .inventory import entity,entities
from .progression import recalculate,learn_skills
from .rules import constants

DAY_MS=86_400_000
MAX_AGE_BONUS=.35
AGE_RAMP_DAYS=120

# Use only the catalogue's top quality group for the sparring roster.
HEROES=(105501,105601,105801,107601,107701,108301,108401,108701,108801)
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
    row=entity(kind)
    star=min(20,max(1,1+rank+age//30))
    role=character(kind,slot,star=star)
    role['level']=level
    learn_skills(role)
    # Higher ladder positions unlock and train more of each hero's real skills.
    skill_level=max(1,min(15,1+rank+age//12))
    role['skills']={str(skill):{'kindId':skill,'level':skill_level} for skill in row['skillIds'][:min(len(row['skillIds']),1+rank//4+age//30)]}
    if role['star']>=4:
        role['awakeLevel']=min(20,max(0,rank+age//14))
        learn_skills(role)
        for skill in role['awakeSkills'].values():skill['level']=min(skill.get('maxLevel',30),max(1,1+rank+age//15))
    # Progress the six core techniques with the hero, like player equipment.
    for item in role['equipments'].values():item['level']=max(1,min(level,1+rank*2+age//2))
    # Equip actual catalogue artifacts/capsules/stones on the slots that are
    # available at this awakening rank, so progression changes combat attrs.
    catalog=entities();cfg=constants('server.EQUIPMENTS.CONSTS')
    gear_tier=max(1,min(20,1+rank//2+age//20))
    capsule_tier=(2,4,7,12,15,18)[min(5,max(0,rank//5))]
    for typ,slots_key in (('stone','STONE_ITEM_TYPES'),('artifact','ARTIFACT_ITEM_TYPES'),('capsule','CAPSULE_ITEM_TYPES')):
        ceiling=capsule_tier if typ=='capsule' else gear_tier
        choices=sorted((e for e in catalog.values() if e.get('type')==typ and int(e.get('color',0))<=ceiling),key=lambda e:(e.get('color',0),e['kindId']))
        if not choices:continue
        slots=cfg[slots_key]
        available=[s for s in slots if role['awakeLevel']>=cfg['EQUIP_TYPE_NEED_AWAKE_LEVEL_MAP'].get(s,0)]
        for index,slot_name in enumerate(available):
            compatible=choices
            if typ=='stone':compatible=[e for e in choices if e.get('equipmentType')==slot_name]
            if not compatible:continue
            item=copy.deepcopy(compatible[(rank+age+index)%len(compatible)])
            item={'kindId':item['kindId'],'count':1}
            if typ=='artifact':item['star']=max(0,min(10,rank//2+age//20))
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

def build_team(rank,player=None,heroes=None,team_size=None):
    robot=next(r for r in table('robot')if r['miniRange']<=rank<=r['maxRange'])
    player=player or {'level':robot['level'],'ctime':int(time.time()*1000)-max(0,rank-1)*DAY_MS,'team':{'roles':{}},'power':1}
    age=age_days(player)
    # Grow the bot close to the player's actual level while keeping early
    # ladder opponents behind through their real star/awakening/gear stage.
    level=min(max(1,int(player.get('level',robot['level']))),robot['level']+rank*3+age//14)
    roster=tuple(heroes or HEROES)
    if not roster:roster=HEROES
    # Most PvP NPCs use three to five heroes. Bracket bots can request a
    # larger roster so their separate lineups never reuse the same hero.
    roster_count=min(max(1,int(team_size)),len(roster)) if team_size is not None else min(5,3+rank//8+age//30)
    roles={}
    for slot in range(1,roster_count+1):
        kind=roster[(rank*3+slot*5-1)%len(roster)]
        roles[str(slot)]=_role_for(kind,slot,level,rank,age)
    power=sum(int(r.get('power',0))for r in roles.values())
    first=roles['1']
    return {'id':-rank,'userId':None,'name':'Chiến binh '+str(rank),'level':level,'serverId':1,'photoInfo':{'photoImgId':entity(first['kindId'])['imgId'],'shipImgId':900},'power':power,'team':{'roles':roles,'friendshipAttr':{'hp':0,'atk':0,'def':0,'mdef':0},'titleAttr':{}},'bag':{'items':{}},'arena':{'defenseTeamIndexs':list(roles),'defenseShipIndexs':[]}}

def _progression_stage(player,rank,max_rank,target_power):
    rank_progress=(max(1,min(int(rank),int(max_rank)))-1)/max(1,int(max_rank)-1)
    ratio=max(.1,min(2.0,(int(target_power) if target_power else player_power(player))/player_power(player)))
    difficulty=(ratio-.55)/.65
    age=min(1.0,age_days(player)/AGE_RAMP_DAYS)
    level_progress=min(8,max(0,int(player.get('level',1))//15))
    return max(6,min(30,round(6+rank_progress*4+max(0,min(1,difficulty))*12+age*4+level_progress*2)))

def adapt(bot,player,rank,max_rank=20,base_ratio=.55,top_ratio=1.20,target_power=None,heroes=None,team_size=None):
    """Build a real, progressively upgraded roster instead of scaling raw stats."""
    stage=_progression_stage(player,rank,max_rank,target_power)
    fresh=build_team(stage,player,heroes,team_size)
    bot.update({k:v for k,v in fresh.items() if k not in ('id','userId')})
    bot['id']=bot.get('id',-rank)
    bot['privateBotProgressionStage']=stage
    return bot

def adapt_persisted(store,bot,owner,mode,bracket,player,rank,max_rank=20,target_power=None,heroes=None,team_size=None):
    """Persist a separate Dragon Ball bot profile for each player and ladder opponent."""
    stage=_progression_stage(player,rank,max_rank,target_power)
    bot_id=int(bot.get('id',-rank))
    row=store.db.execute('SELECT data,rank FROM pvp_bot_profiles WHERE owner=? AND mode=? AND bracket=? AND bot=?',(owner,mode,str(bracket or ''),bot_id)).fetchone()
    if row:
        saved=json.loads(row['data'])
        if int(saved.get('privateBotProgressionStage',0))>=stage:
            return saved
    adapt(bot,player,rank,max_rank,target_power=target_power,heroes=heroes,team_size=team_size)
    store.db.execute('INSERT INTO pvp_bot_profiles(owner,mode,bracket,bot,rank,data,updated) VALUES(?,?,?,?,?,?,?) ON CONFLICT(owner,mode,bracket,bot) DO UPDATE SET rank=excluded.rank,data=excluded.data,updated=excluded.updated',(owner,mode,str(bracket or ''),bot_id,rank,json.dumps(bot,separators=(',',':')),int(time.time())))
    return bot
