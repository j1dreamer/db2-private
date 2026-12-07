"""Low-rate background NPC challenges against real arena ladder players."""
import json,secrets,time
from . import arena,arena3v3
from .battle import simulate_async
from .rules import constants

FIRST_CHALLENGE=2*3600
SETTINGS_KEY='pvp-bot-settings'
DEFAULT_SETTINGS={'powerPercent':115,'cooldownHours':8}

def settings(store):
    from . import liveops
    value=liveops.record(store,SETTINGS_KEY,DEFAULT_SETTINGS)
    row=store.db.execute('SELECT version FROM ops_records WHERE key=?',(SETTINGS_KEY,)).fetchone()
    return {**DEFAULT_SETTINGS,**value,'version':row[0]if row else 0}

def save_settings(store,body):
    from . import liveops
    from .state import integer
    data={'powerPercent':integer(body.get('powerPercent'),'Sức mạnh bot',40,160),'cooldownHours':integer(body.get('cooldownHours'),'Khoảng cách lượt bot',1,72)}
    liveops.put(store,SETTINGS_KEY,data,body.get('version'))

def _squad_power(p,limit):
    return sum(sorted((max(0,int(r.get('power',0)))for r in p.get('team',{}).get('roles',{}).values()),reverse=True)[:limit])

def _schedule(p,mode,now,delay):
    state=p.setdefault('privateBotPvP',{})
    state[mode]=now+delay

def _arena_candidate(store,p):
    own=store.db.execute('SELECT rank FROM arena_entries WHERE player=? AND source="player"',(p['id'],)).fetchone()
    if not own:return None
    bot=store.db.execute('SELECT player,rank FROM arena_entries WHERE source="npc" AND rank>? ORDER BY rank LIMIT 1',(own['rank'],)).fetchone()
    return ('arena',own['rank'],bot['player'],bot['rank'])if bot else None

def _three_candidate(store,p):
    if p['level']<40 or len(p.get('team',{}).get('roles',{}))<15:return None
    level=arena3v3.bracket(p['level'])
    own=store.db.execute('SELECT rank FROM multi_ladder WHERE mode=? AND bracket=? AND player=? AND source="player"',(arena3v3.MODE,level,p['id'])).fetchone()
    if not own:return None
    bot=store.db.execute('SELECT player,rank FROM multi_ladder WHERE mode=? AND bracket=? AND source="npc" AND rank>? ORDER BY rank LIMIT 1',(arena3v3.MODE,level,own['rank'])).fetchone()
    return ('arena3v3',own['rank'],bot['player'],bot['rank'],level)if bot else None

async def _play_arena(store,p,choice):
    _,player_rank,bot_id,bot_rank=choice
    difficulty=settings(store)['powerPercent']/100
    bot=arena.participant(store,bot_id,p,target_power=max(1,int(_squad_power(p,5)*difficulty)))[0]
    attack=arena.raw_team(bot);defense=arena.raw_team(p);seed=secrets.randbelow(2**31-1)+1
    result=await simulate_async({'mode':'pvp','team':arena.combat_raw(attack),'defender':arena.combat_raw(defense),'seed':seed})
    return {'mode':'arena','playerRank':player_rank,'botId':bot_id,'botRank':bot_rank,'bot':bot,'attack':attack,'defense':defense,'seed':seed,'isWin':result['isWin'],'damage':result['damageMap']}

async def _play_three(store,p,choice):
    _,player_rank,bot_id,bot_rank,level=choice
    power=max(1,int(_squad_power(p,15)*settings(store)['powerPercent']/100))
    bot,_,_=arena3v3.participant(store,bot_id,level,p,power)
    attack=arena3v3.raw_multi(bot);defense=arena3v3.raw_multi(p);seed=secrets.randbelow(2**31-1)+1
    run={'attack':attack,'defense':defense,'seed':seed}
    is_win,win_map,damage=await arena3v3.replay(run)
    return {'mode':'arena3v3','playerRank':player_rank,'botId':bot_id,'botRank':bot_rank,'level':level,'bot':bot,'attack':attack,'defense':defense,'seed':seed,'isWin':is_win,'winMap':win_map,'damage':damage}

def _commit_result(store,pid,result,now):
    mode=result['mode']
    with store.transaction():
        row=store.db.execute('SELECT data FROM players WHERE id=?',(pid,)).fetchone()
        if not row:return False
        p=json.loads(row['data']);state=p.setdefault('privateBotPvP',{});state[mode]=now+settings(store)['cooldownHours']*3600
        if mode=='arena':
            player=store.db.execute('SELECT rank FROM arena_entries WHERE player=? AND source="player"',(pid,)).fetchone()
            bot=store.db.execute('SELECT rank,source FROM arena_entries WHERE player=?',(result['botId'],)).fetchone()
            if not player or not bot or bot['source']!='npc' or player['rank']!=result['playerRank']or bot['rank']!=result['botRank']:
                store.save(p);return False
            up=0
            if result['isWin']:
                store.db.execute('UPDATE arena_entries SET rank=0 WHERE player=?',(pid,));store.db.execute('UPDATE arena_entries SET rank=? WHERE player=?',(player['rank'],result['botId']));store.db.execute('UPDATE arena_entries SET rank=? WHERE player=?',(bot['rank'],pid));up=bot['rank']-player['rank'];p.setdefault('arena',{})['rank']=bot['rank']
            else:up=0
            report={'id':secrets.token_hex(12),'type':'arena','ctime':int(time.time()*1000),'attackTeam':result['attack'],'defenseTeam':result['defense'],'seed':result['seed'],'isWin':result['isWin'],'damageMap':result['damage'],'bgImgId':next(iter(constants('battle.ARENA_BACKGROUND_IMG_IDS'))),'up':up,'privateBotAttack':True}
        else:
            level=result['level'];player=store.db.execute('SELECT rank FROM multi_ladder WHERE mode=? AND bracket=? AND player=? AND source="player"',(arena3v3.MODE,level,pid)).fetchone();bot=store.db.execute('SELECT rank,source FROM multi_ladder WHERE mode=? AND bracket=? AND player=?',(arena3v3.MODE,level,result['botId'])).fetchone()
            if not player or not bot or bot['source']!='npc' or player['rank']!=result['playerRank']or bot['rank']!=result['botRank']:
                store.save(p);return False
            up=0
            if result['isWin']:
                arena3v3.accrue(p)
                store.db.execute('UPDATE multi_ladder SET rank=0 WHERE mode=? AND bracket=? AND player=?',(arena3v3.MODE,level,pid));store.db.execute('UPDATE multi_ladder SET rank=? WHERE mode=? AND bracket=? AND player=?',(player['rank'],arena3v3.MODE,level,result['botId']));store.db.execute('UPDATE multi_ladder SET rank=? WHERE mode=? AND bracket=? AND player=?',(bot['rank'],arena3v3.MODE,level,pid));up=bot['rank']-player['rank'];p.setdefault('arena3v3',{})['rank']=bot['rank']
                p['arena3v3']['hourCoin']=arena3v3.hour_coin(bot['rank'])
            report={'id':secrets.token_hex(12),'type':arena3v3.MODE,'ctime':int(time.time()*1000),'attackerId':result['botId'],'attackTeam':result['attack'],'defenseTeam':result['defense'],'seed':result['seed'],'isWin':result['isWin'],'winPlayerIdMap':result['winMap'],'damageMapMap':result['damage'],'bgImgId':next(iter(constants('battle.ARENA_BACKGROUND_IMG_IDS'))),'up':up,'privateBotAttack':True}
        store.db.execute('INSERT INTO battle_reports VALUES(?,?,?,?,?)',(report['id'],mode,result['botId'],pid,json.dumps(report)))
        store.save(p);store.audit('private_bot_pvp',{'mode':mode,'player':pid,'bot':result['botId'],'win':result['isWin']})
        if result['isWin']:
            store.notify(p['userId'],'onSync',{'code':200,**({'arena':p['arena']}if mode=='arena'else{'arena3v3':p['arena3v3']})})
        return True

async def run_once(store,limit=1):
    """Initialize cooldowns and process at most one due NPC challenge per tick."""
    now=int(time.time());due=[]
    with store.transaction():
        # Seed the ordinary arena once; 3v3 seeds lazily when qualified players exist.
        arena.seed_ladder(store)
        arena3v3.seed_ladders(store)
        rows=store.db.execute('SELECT id,data FROM players ORDER BY id').fetchall()
        for row in rows:
            p=json.loads(row['data']);available=[];dirty=False
            for mode,candidate in (('arena',_arena_candidate(store,p)),('arena3v3',_three_candidate(store,p))):
                if not candidate:continue
                state=p.setdefault('privateBotPvP',{});timestamp=int(state.get(mode,0))
                if not timestamp:
                    _schedule(p,mode,now,FIRST_CHALLENGE+secrets.randbelow(FIRST_CHALLENGE));dirty=True
                elif timestamp<=now:available.append((timestamp,p['id'],mode,candidate))
            if p.get('privateBotPvP') and any(k not in ('arena','arena3v3')for k in p['privateBotPvP']):p['privateBotPvP']={k:v for k,v in p['privateBotPvP'].items()if k in ('arena','arena3v3')};dirty=True
            if dirty:store.save(p)
            due.extend(available)
    for _,pid,mode,candidate in sorted(due)[:limit]:
        row=store.db.execute('SELECT data FROM players WHERE id=?',(pid,)).fetchone()
        if not row:continue
        p=json.loads(row['data'])
        try:
            result=await (_play_arena(store,p,candidate)if mode=='arena'else _play_three(store,p,candidate))
            _commit_result(store,pid,result,now)
        except Exception as exc:
            with store.transaction():
                row=store.db.execute('SELECT data FROM players WHERE id=?',(pid,)).fetchone()
                if row:
                    p=json.loads(row['data']);_schedule(p,mode,now,3600);store.save(p)
            store.audit('private_bot_pvp_error',{'mode':mode,'player':pid,'error':str(exc)[:300]})
