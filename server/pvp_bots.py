"""Per-player adaptive strength for private matchmaking sparring bots."""
import time

DAY_MS=86_400_000
MAX_AGE_BONUS=.35
AGE_RAMP_DAYS=120
MAX_STAT_SCALE=1500

def player_power(player):
    """Use the player's real squad strength rather than total owned roster power."""
    roles=list(player.get('team',{}).get('roles',{}).values())
    powers=sorted((max(0,int(r.get('power',0))) for r in roles),reverse=True)
    squad=sum(powers[:5])
    return max(1,squad if squad else int(player.get('power',0)))

def age_days(player):
    created=int(player.get('ctime',int(time.time()*1000)) or 0)
    if created<10_000_000_000:created*=1000
    return max(0,(int(time.time()*1000)-created)//DAY_MS)

def adapt(bot,player,rank,max_rank=20,base_ratio=.55,top_ratio=1.20,target_power=None):
    """Scale a bot snapshot against a player, with harder ranks and account age.

    Rank 1 is the strongest opponent. Age growth caps after 120 days; the target
    also tracks the player's actual combat power, so stronger accounts keep pace.
    """
    roles=list(bot.get('team',{}).get('roles',{}).values())
    base_power=sum(max(0,int(r.get('power',0))) for r in roles)
    if not roles or base_power<=0:return bot
    rank=max(1,min(int(rank),max(1,int(max_rank))))
    rank_progress=(rank-1)/max(1,int(max_rank)-1)
    rank_ratio=top_ratio-(top_ratio-base_ratio)*rank_progress
    age_bonus=min(MAX_AGE_BONUS,age_days(player)*MAX_AGE_BONUS/AGE_RAMP_DAYS)
    target=max(1,int(target_power))if target_power is not None else player_power(player)
    target*=rank_ratio*(1+age_bonus)
    scale=max(1.0,min(MAX_STAT_SCALE,target/base_power))
    for role in roles:
        for field in ('attr','initAttr'):
            attrs=role.get(field)
            if isinstance(attrs,dict):
                for stat in ('hp','atk','def','mdef'):
                    if stat in attrs:attrs[stat]=max(1,round(attrs[stat]*scale))
        if role.get('power') is not None:role['power']=max(1,round(role['power']*scale))
        # Let the visible level follow account age, but never outrank the player.
        role['level']=min(int(player.get('level',role.get('level',1))),max(int(role.get('level',1)),int(role.get('level',1))+age_days(player)//7))
    bot['power']=sum(int(r.get('power',0)) for r in roles)
    bot['level']=min(int(player.get('level',bot.get('level',1))),max(int(bot.get('level',1)),int(bot.get('level',1))+age_days(player)//7))
    return bot
