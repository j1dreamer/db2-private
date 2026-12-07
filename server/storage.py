import sqlite3,json,secrets,hashlib,hmac,time
from contextlib import contextmanager

def password_hash(password,salt):
    return hashlib.scrypt(password.encode(),salt=bytes.fromhex(salt),n=16384,r=8,p=1).hex()

class Store:
    def __init__(self,path):
        self.db=sqlite3.connect(path,isolation_level=None)
        self.db.row_factory=sqlite3.Row
        self.db.executescript('''PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS accounts(id INTEGER PRIMARY KEY,name TEXT UNIQUE NOT NULL,salt TEXT NOT NULL,password TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY,account INTEGER REFERENCES accounts(id),expires INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE REFERENCES accounts(id),data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS giftcodes(code TEXT PRIMARY KEY,gem INTEGER NOT NULL CHECK(gem>=0),expires INTEGER NOT NULL,max_uses INTEGER NOT NULL CHECK(max_uses>0));
        CREATE TABLE IF NOT EXISTS redemptions(code TEXT REFERENCES giftcodes(code),player INTEGER REFERENCES players(id),PRIMARY KEY(code,player));
        CREATE TABLE IF NOT EXISTS events(id TEXT PRIMARY KEY,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS ops_records(key TEXT PRIMARY KEY,data TEXT NOT NULL,version INTEGER NOT NULL,updated INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS event_window_claims(event TEXT REFERENCES events(id),player INTEGER REFERENCES players(id),period TEXT NOT NULL,PRIMARY KEY(event,player,period));
        CREATE TABLE IF NOT EXISTS event_metrics(player INTEGER REFERENCES players(id),metric TEXT NOT NULL,amount INTEGER NOT NULL CHECK(amount>0),created INTEGER NOT NULL);
        CREATE INDEX IF NOT EXISTS event_metrics_window ON event_metrics(player,metric,created);
        CREATE TABLE IF NOT EXISTS activity_claims(player INTEGER REFERENCES players(id),name TEXT NOT NULL,period TEXT NOT NULL,idx INTEGER NOT NULL,PRIMARY KEY(player,name,period,idx));
        CREATE TABLE IF NOT EXISTS event_claims(event TEXT REFERENCES events(id),player INTEGER REFERENCES players(id),PRIMARY KEY(event,player));
        CREATE TABLE IF NOT EXISTS event_tier_claims(event TEXT REFERENCES events(id),player INTEGER REFERENCES players(id),period TEXT NOT NULL,idx INTEGER NOT NULL,PRIMARY KEY(event,player,period,idx));
        CREATE TABLE IF NOT EXISTS pool_entries(pool INTEGER NOT NULL,entity INTEGER NOT NULL,data TEXT NOT NULL,PRIMARY KEY(pool,entity));
        CREATE TABLE IF NOT EXISTS recruit_periods(name TEXT NOT NULL,period TEXT NOT NULL,end INTEGER NOT NULL,ranking TEXT NOT NULL,settled INTEGER NOT NULL DEFAULT 0,PRIMARY KEY(name,period));
        CREATE TABLE IF NOT EXISTS recruit_scores(name TEXT NOT NULL,period TEXT NOT NULL,player INTEGER NOT NULL REFERENCES players(id),score INTEGER NOT NULL,PRIMARY KEY(name,period,player));
        CREATE TABLE IF NOT EXISTS notifications(id INTEGER PRIMARY KEY AUTOINCREMENT,account INTEGER REFERENCES accounts(id),event TEXT NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS chat_messages(id INTEGER PRIMARY KEY AUTOINCREMENT,player INTEGER REFERENCES players(id),kind INTEGER NOT NULL,scope INTEGER NOT NULL,created INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS task_counters(player INTEGER REFERENCES players(id),name TEXT NOT NULL,period TEXT NOT NULL,value INTEGER NOT NULL,PRIMARY KEY(player,name,period));
        CREATE TABLE IF NOT EXISTS task_claims(player INTEGER REFERENCES players(id),task INTEGER NOT NULL,period TEXT NOT NULL,PRIMARY KEY(player,task,period));
        CREATE TABLE IF NOT EXISTS arena_entries(player INTEGER PRIMARY KEY,rank INTEGER UNIQUE NOT NULL,source TEXT NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS pvp_bot_profiles(owner INTEGER NOT NULL REFERENCES players(id),mode TEXT NOT NULL,bracket TEXT NOT NULL DEFAULT '',bot INTEGER NOT NULL,rank INTEGER NOT NULL,data TEXT NOT NULL,updated INTEGER NOT NULL,PRIMARY KEY(owner,mode,bracket,bot));
        CREATE TABLE IF NOT EXISTS pvp_runs(player INTEGER REFERENCES players(id),mode TEXT NOT NULL,data TEXT NOT NULL,expires INTEGER NOT NULL,PRIMARY KEY(player,mode));
        CREATE TABLE IF NOT EXISTS battle_reports(id TEXT PRIMARY KEY,mode TEXT NOT NULL,attacker INTEGER NOT NULL,defender INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS multi_ladder(mode TEXT NOT NULL,bracket TEXT NOT NULL,player INTEGER NOT NULL,rank INTEGER NOT NULL,source TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(mode,bracket,player),UNIQUE(mode,bracket,rank));
        CREATE TABLE IF NOT EXISTS worship_counts(mode TEXT NOT NULL,player INTEGER NOT NULL,value INTEGER NOT NULL,PRIMARY KEY(mode,player));
        CREATE TABLE IF NOT EXISTS guilds(id INTEGER PRIMARY KEY,name TEXT UNIQUE NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS guild_members(player INTEGER PRIMARY KEY REFERENCES players(id),guild INTEGER REFERENCES guilds(id),role TEXT NOT NULL,joined INTEGER NOT NULL,contribution INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS guild_requests(guild INTEGER REFERENCES guilds(id),player INTEGER REFERENCES players(id),created INTEGER NOT NULL,PRIMARY KEY(guild,player));
        CREATE TABLE IF NOT EXISTS guild_war_days(mode TEXT NOT NULL,day TEXT NOT NULL,PRIMARY KEY(mode,day));
        CREATE TABLE IF NOT EXISTS guild_war_rooms(mode TEXT NOT NULL,day TEXT NOT NULL,room INTEGER NOT NULL,guild1 INTEGER NOT NULL,guild2 INTEGER NOT NULL,data TEXT NOT NULL,PRIMARY KEY(mode,day,room));
        CREATE TABLE IF NOT EXISTS guild_war_history(mode TEXT NOT NULL,guild INTEGER NOT NULL,wins INTEGER NOT NULL,losses INTEGER NOT NULL,PRIMARY KEY(mode,guild));
        CREATE TABLE IF NOT EXISTS guild_war_awards(mode TEXT NOT NULL,day TEXT NOT NULL,player INTEGER REFERENCES players(id),PRIMARY KEY(mode,day,player));
        CREATE TABLE IF NOT EXISTS resource_rooms(day TEXT NOT NULL,level TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(day,level));
        CREATE TABLE IF NOT EXISTS resource_registrations(day TEXT NOT NULL,player INTEGER REFERENCES players(id),level TEXT NOT NULL,PRIMARY KEY(day,player));
        CREATE TABLE IF NOT EXISTS resource_awards(day TEXT NOT NULL,level TEXT NOT NULL,player INTEGER REFERENCES players(id),kind TEXT NOT NULL,PRIMARY KEY(day,level,player,kind));
        CREATE TABLE IF NOT EXISTS resource_champions(level TEXT PRIMARY KEY,player INTEGER REFERENCES players(id),data TEXT NOT NULL,day TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS resource_worship(day TEXT NOT NULL,player INTEGER REFERENCES players(id),level TEXT NOT NULL,champion INTEGER REFERENCES players(id),PRIMARY KEY(day,player,level));
        CREATE TABLE IF NOT EXISTS top_arena_seats(season INTEGER NOT NULL,no INTEGER NOT NULL,player INTEGER REFERENCES players(id),joined INTEGER NOT NULL,paid INTEGER NOT NULL,end INTEGER NOT NULL,PRIMARY KEY(season,no),UNIQUE(season,player));
        CREATE TABLE IF NOT EXISTS top_arena_settlements(season INTEGER NOT NULL,no INTEGER NOT NULL,player INTEGER REFERENCES players(id),PRIMARY KEY(season,no,player));
        CREATE TABLE IF NOT EXISTS tournament_rooms(mode TEXT NOT NULL,theme INTEGER NOT NULL,season TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(mode,theme,season));
        CREATE TABLE IF NOT EXISTS tournament_champions(mode TEXT NOT NULL,theme INTEGER NOT NULL,level TEXT NOT NULL,player INTEGER REFERENCES players(id),data TEXT NOT NULL,season TEXT NOT NULL,PRIMARY KEY(mode,theme,level));
        CREATE TABLE IF NOT EXISTS tournament_awards(mode TEXT NOT NULL,theme INTEGER NOT NULL,season TEXT NOT NULL,player INTEGER REFERENCES players(id),stage TEXT NOT NULL,PRIMARY KEY(mode,theme,season,player,stage));
        CREATE TABLE IF NOT EXISTS tournament_worship(mode TEXT NOT NULL,theme INTEGER NOT NULL,day TEXT NOT NULL,player INTEGER REFERENCES players(id),level TEXT NOT NULL,champion INTEGER REFERENCES players(id),PRIMARY KEY(mode,theme,day,player,level));
        CREATE TABLE IF NOT EXISTS boss_damage(mode TEXT NOT NULL,day TEXT NOT NULL,scope INTEGER NOT NULL,bracket TEXT NOT NULL,player INTEGER REFERENCES players(id),damage REAL NOT NULL,info TEXT NOT NULL,PRIMARY KEY(mode,day,scope,bracket,player));
        CREATE TABLE IF NOT EXISTS boss_settlements(mode TEXT NOT NULL,day TEXT NOT NULL,scope INTEGER NOT NULL,bracket TEXT NOT NULL,player INTEGER REFERENCES players(id),rank INTEGER NOT NULL,PRIMARY KEY(mode,day,scope,bracket,player));
        CREATE TABLE IF NOT EXISTS time_peak_claims(player INTEGER REFERENCES players(id),smap INTEGER NOT NULL,PRIMARY KEY(player,smap));
        CREATE TABLE IF NOT EXISTS cooperative_teams(id INTEGER PRIMARY KEY AUTOINCREMENT,mode TEXT NOT NULL,day TEXT NOT NULL,status INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS cooperative_scores(mode TEXT NOT NULL,period TEXT NOT NULL,player INTEGER REFERENCES players(id),score INTEGER NOT NULL,PRIMARY KEY(mode,period,player));
        CREATE TABLE IF NOT EXISTS cooperative_awards(mode TEXT NOT NULL,period TEXT NOT NULL,team INTEGER NOT NULL,player INTEGER REFERENCES players(id),PRIMARY KEY(mode,period,team,player));
        CREATE TABLE IF NOT EXISTS island_scores(week TEXT NOT NULL,kind TEXT NOT NULL,player INTEGER REFERENCES players(id),score INTEGER NOT NULL,PRIMARY KEY(week,kind,player));
        CREATE TABLE IF NOT EXISTS island_awards(week TEXT NOT NULL,kind TEXT NOT NULL,player INTEGER REFERENCES players(id),PRIMARY KEY(week,kind,player));
        CREATE TABLE IF NOT EXISTS island_sessions(id INTEGER PRIMARY KEY AUTOINCREMENT,owner INTEGER REFERENCES players(id),guard INTEGER REFERENCES players(id),area INTEGER NOT NULL,resource INTEGER NOT NULL,ctime INTEGER NOT NULL,finish INTEGER NOT NULL,active INTEGER NOT NULL,claimed INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE UNIQUE INDEX IF NOT EXISTS island_point ON island_sessions(area,resource)WHERE active=1 AND resource>0;
        CREATE TABLE IF NOT EXISTS practice_sessions(mode TEXT NOT NULL,player INTEGER REFERENCES players(id),ctime INTEGER NOT NULL,data TEXT NOT NULL,finish INTEGER NOT NULL,settled INTEGER NOT NULL,PRIMARY KEY(mode,player,ctime));
        CREATE TABLE IF NOT EXISTS eye_occupations(id INTEGER PRIMARY KEY,player INTEGER REFERENCES players(id),day TEXT NOT NULL,type TEXT NOT NULL,rank INTEGER NOT NULL,start INTEGER NOT NULL,finish INTEGER NOT NULL,ready INTEGER NOT NULL,data TEXT NOT NULL,active INTEGER NOT NULL,rewarded INTEGER NOT NULL);
        CREATE UNIQUE INDEX IF NOT EXISTS eye_one_team ON eye_occupations(player) WHERE active=1;
        CREATE UNIQUE INDEX IF NOT EXISTS eye_one_seat ON eye_occupations(rank) WHERE active=1 AND type='public';
        CREATE INDEX IF NOT EXISTS chat_channel ON chat_messages(kind,scope,id);
        CREATE INDEX IF NOT EXISTS chat_sender ON chat_messages(player,id);
        CREATE TABLE IF NOT EXISTS friend_requests(source INTEGER REFERENCES players(id),target INTEGER REFERENCES players(id),created INTEGER NOT NULL,PRIMARY KEY(source,target));
        CREATE TABLE IF NOT EXISTS friend_links(a INTEGER REFERENCES players(id),b INTEGER REFERENCES players(id),PRIMARY KEY(a,b));
        CREATE TABLE IF NOT EXISTS friend_gifts(source INTEGER REFERENCES players(id),target INTEGER REFERENCES players(id),day TEXT NOT NULL,received INTEGER NOT NULL,PRIMARY KEY(source,target,day));
        CREATE TABLE IF NOT EXISTS adventure_runs(player INTEGER PRIMARY KEY REFERENCES players(id),data TEXT NOT NULL,expires INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY,created INTEGER NOT NULL,action TEXT NOT NULL,detail TEXT NOT NULL);
        ''')
        self.prepare_rules_baseline(path)
        self.prepare_voucher_pass_code()
        self.disable_legacy_exchange_once()
        self.update_voucher_exchange_once()
        self.update_event_rewards_once()
        self.prepare_ticket_sink_event_once()
    def prepare_ticket_sink_event_once(self):
        """Install capped ticket sinks and a recurring two-hour gold chest event."""
        from . import liveops
        from .commerce import EXCHANGES
        from copy import deepcopy
        from datetime import datetime,timezone,timedelta
        marker='ticket-sink-gold-chest-v1'
        if liveops.record(self,marker):return
        zone=timezone(timedelta(hours=7));now=datetime.now(zone)
        start=now.replace(hour=20,minute=0,second=0,microsecond=0)
        if start<=now:start+=timedelta(days=1)
        end=start+timedelta(hours=2);until=start+timedelta(days=7)
        event={
            'id':'gold_chest_spend_2h','name':'Rương Vàng · Tiêu Gem',
            'start':int(start.timestamp()),'end':int(end.timestamp()),'repeat':'daily','until':int(until.timestamp()),
            'enabled':True,'showIcon':True,'showLobby':True,'iconImage':'132','iconOrder':5,
            'priority':150,'minLevel':1,
            'description':'20:00–22:00 mỗi ngày. Tiêu Gem để nhận vé quay giới hạn; mỗi mốc nhận một lần trong ngày.',
            'requirement':{'metric':'gem_spent','target':100000},
            'rewards':[{'entityId':88,'count':1,'extra':{}}],
            'extraTiers':[{'target':250000,'rewards':[{'entityId':114,'count':1,'extra':{}}]},
                          {'target':500000,'rewards':[{'entityId':89,'count':1,'extra':{}}]}]
        }
        from .liveops import event_save
        event=event_save(event)
        with self.transaction():
            if liveops.record(self,marker):return
            configs=liveops.record(self,'economy:exchanges',{})
            ticket=deepcopy(configs.get('privateTicketExchange',EXCHANGES['privateTicketExchange']))
            for row in ticket.get('list',[]):
                if row.get('id') in (90001,90002,90003,90004,90005):row['maxBuyTimes']=min(int(row.get('maxBuyTimes',5)),5)
            offers=(
                {'id':90086,'getDesc':'88x1','needDesc':'121x1000','maxBuyTimes':2},
                {'id':90087,'getDesc':'89x1','needDesc':'121x2000','maxBuyTimes':1},
                {'id':90088,'getDesc':'114x1','needDesc':'121x1500','maxBuyTimes':1},
            )
            ids={row.get('id')for row in ticket.get('list',[])}
            ticket['list'].extend(deepcopy(row)for row in offers if row['id']not in ids)
            ticket['list'].sort(key=lambda row:row.get('id',0))
            configs['privateTicketExchange']=ticket
            resource=deepcopy(configs.get('privateResourceExchange',EXCHANGES['privateResourceExchange']))
            for row in resource.get('list',[]):
                if row.get('id')==90152:row['maxBuyTimes']=min(int(row.get('maxBuyTimes',5)),5)
            configs['privateResourceExchange']=resource
            liveops.put(self,'economy:exchanges',configs)
            existing=self.db.execute('SELECT 1 FROM events WHERE id=?',(event['id'],)).fetchone()
            if not existing:self.db.execute('INSERT INTO events VALUES(?,?)',(event['id'],json.dumps(event,ensure_ascii=False)))
            liveops.put(self,marker,{'event':event['id'],'start':event['start'],'end':event['end'],'dailyHours':'20:00-22:00','ticketLimits':5})
    def update_event_rewards_once(self):
        from .liveops import put,record
        if record(self,'event-rewards-v2'):return
        with self.transaction():
            if record(self,'event-rewards-v2'):return
            configs=record(self,'economy:exchanges',{})
            if 'privateRuins' in configs:
                configs['privateRuins']['enabled']=True;put(self,'economy:exchanges',configs)
            daily=record(self,'activity:task_active')
            if daily.get('rewards'):
                for rows,letter in zip(daily['rewards'],(125,145,151,157,125)):
                    existing={r['entityId'] for r in rows}
                    rows.extend({'entityId':k,'count':n,'extra':{}} for k,n in ((121,10),(124,10),(letter,1)) if k not in existing)
                put(self,'activity:task_active',daily)
            active_rewards=record(self,'economy:dailyActiveRewards')
            if active_rewards:
                for point,letter in zip(sorted(active_rewards,key=int),(125,145,151,157)):
                    rows=active_rewards[point];existing={r['entityId'] for r in rows}
                    rows.extend({'entityId':k,'count':n,'extra':{}} for k,n in ((121,10),(124,10),(letter,1)) if k not in existing)
                put(self,'economy:dailyActiveRewards',active_rewards)
            dream=record(self,'activity:dream')
            if dream.get('options'):
                opt=dream['options'];tiles=[[{'entityId':k,'count':n,'extra':{}}] for k,n in ((333,1),(50670,10),(50680,10),(50320,10))]
                opt['tiles']=tiles;opt['linkRuins']=True
                for key,value in opt.get('board',{}).items():
                    if value!='event':opt['board'][key]=tiles[(int(key)-1)%4]
                put(self,'activity:dream',dream)
            put(self,'event-rewards-v2',{'done':True})
    def update_voucher_exchange_once(self):
        from .liveops import put,record
        if record(self,'voucher-exchange-recipes-v2'):return
        with self.transaction():
            if record(self,'voucher-exchange-recipes-v2'):return
            configs=record(self,'economy:exchanges',{});shop=configs.get('privateResourceExchange')
            if shop:
                rows=shop.get('list',[])
                for row in rows:
                    if row.get('id')==90150 and row.get('needDesc')=='125x1,145x1,151x1,157x1' and row.get('getDesc')=='1x1000':row.update(needDesc='125x1,145x1,151x1',getDesc='2x1000',maxBuyTimes=25)
                for row in ({'id':90151,'getDesc':'1x1000','needDesc':'157x1','maxBuyTimes':25},{'id':90152,'getDesc':'2x1000','needDesc':'1x2500','maxBuyTimes':100}):
                    if not any(r.get('id')==row['id'] for r in rows):rows.append(row)
                put(self,'economy:exchanges',configs)
            put(self,'voucher-exchange-recipes-v2',{'done':True})
    def disable_legacy_exchange_once(self):
        from .liveops import put,record
        if record(self,'disable-legacy-exchange-v1'):return
        with self.transaction():
            if record(self,'disable-legacy-exchange-v1'):return
            configs=record(self,'economy:exchanges',{})
            if 'exchange' in configs:
                configs['exchange']['enabled']=False;put(self,'economy:exchanges',configs)
            put(self,'disable-legacy-exchange-v1',{'done':True})
    def prepare_voucher_pass_code(self):
        from .liveops import put,record
        if record(self,'voucher-pass-code-v2'):return
        with self.transaction():
            if record(self,'voucher-pass-code-v2'):return
            self.db.execute('INSERT OR IGNORE INTO giftcodes VALUES(?,?,?,?)',('PASS30FREE',0,4102444800,1000000))
            self.db.execute('UPDATE giftcodes SET expires=?,max_uses=max(max_uses,?) WHERE code=?',(4102444800,1000000,'PASS30FREE'))
            config=record(self,'giftcode:PASS30FREE')
            config.update(enabled=True,passDays=30)
            config.setdefault('rewards',[])
            put(self,'giftcode:PASS30FREE',config)
            # Players who already redeemed the old code while its pass config
            # was missing should receive the promised first 30-day entitlement.
            now=time.time()
            for (player_id,data_json) in self.db.execute('SELECT p.id,p.data FROM redemptions r JOIN players p ON p.id=r.player WHERE r.code=?',('PASS30FREE',)).fetchall():
                data=json.loads(data_json)
                if not data.get('privateVoucherPassUntil'):
                    data['privateVoucherPassUntil']=now+30*86400
                    self.db.execute('UPDATE players SET data=? WHERE id=?',(json.dumps(data,ensure_ascii=False),player_id))
            put(self,'voucher-pass-code-v2',{'done':True})
    def prepare_rules_baseline(self,path):
        """Snapshot existing committed SQLite state before the one-time rules switch."""
        from pathlib import Path
        baseline=json.loads((Path(__file__).resolve().parents[1]/'tables/canonical-policy.json').read_text())['baseline']
        row=self.db.execute("SELECT data FROM ops_records WHERE key='rules-baseline'").fetchone()
        if row and json.loads(row[0]).get('baseline')==baseline:return
        backup=None
        if str(path)!=':memory:' and self.db.execute('SELECT count(*)FROM players').fetchone()[0]:
            folder=Path(path).resolve().parent/'backups';folder.mkdir(parents=True,exist_ok=True)
            backup=folder/('before-'+baseline+'-'+time.strftime('%Y%m%d-%H%M%S')+'-'+secrets.token_hex(3)+'.sqlite3')
            target=sqlite3.connect(backup)
            try:
                self.db.backup(target)
                if target.execute('PRAGMA integrity_check').fetchone()[0]!='ok':raise ValueError('Sao lưu dữ liệu trước khi chuyển luật thất bại')
            finally:target.close()
        self.db.execute("INSERT OR REPLACE INTO ops_records VALUES('rules-baseline',?,1,?)",(json.dumps({'baseline':baseline,'backup':str(backup)if backup else None}),int(time.time())))
    @contextmanager
    def transaction(self):
        self.db.execute('BEGIN IMMEDIATE')
        try:yield;self.db.execute('COMMIT')
        except BaseException:self.db.execute('ROLLBACK');raise
    def register(self,name,password):
        if not 3<=len(name)<=40 or not 6<=len(password)<=256:raise ValueError('Tên 3–40 ký tự, mật khẩu 6–256 ký tự')
        salt=secrets.token_hex(16)
        self.db.execute('INSERT INTO accounts(name,salt,password) VALUES(?,?,?)',(name,salt,password_hash(password,salt)))
    def login(self,name,password):
        row=self.db.execute('SELECT * FROM accounts WHERE name=?',(name,)).fetchone()
        if not row or not hmac.compare_digest(row['password'],password_hash(password,row['salt'])):return None
        token=secrets.token_urlsafe(32)
        self.db.execute('INSERT INTO sessions VALUES(?,?,?)',(token,row['id'],int(time.time())+86400))
        return row['id'],token
    def account(self,token):
        row=self.db.execute('SELECT account FROM sessions WHERE token=? AND expires>?',(token,int(time.time()))).fetchone()
        return row[0] if row else None
    def player(self,account):
        started=time.perf_counter()
        try:return self._player(account)
        finally:
            elapsed=(time.perf_counter()-started)*1000
            if elapsed>=250:print(f'PLAYER refresh {elapsed:.1f}ms',flush=True)
    def _player(self,account):
        # Profile migration and its one-time gifts must commit together.
        if not self.db.in_transaction:
            with self.transaction():return self._player(account)
        row=self.db.execute('SELECT id,data FROM players WHERE account=?',(account,)).fetchone()
        if not row:return None
        data=json.loads(row['data'])
        from .profile import upgrade_profile
        had_starter_gift=bool(data.get('privateStarterTicketsGranted'))
        if upgrade_profile(data,account):
            if not had_starter_gift and data.get('privateStarterTicketsGranted'):
                self.audit('starter_tickets',{'player':data['id'],'items':{'119':1,'120':1}})
            self.save(data);self.audit('profile_migration',{'player':data['id'],'schema':data['profileSchemaVersion']})
        if not data.get('privateSpShardBoxStackFixV1'):
            from .inventory import coalesce_sp_shard_boxes
            coalesce_sp_shard_boxes(data)
            data['privateSpShardBoxStackFixV1']=1
            self.save(data)
        from .state import refresh_time, fingerprint, defer_refresh_snapshots
        before_refresh=fingerprint(data)
        with defer_refresh_snapshots(data):
            changed=refresh_time(data)
            from .social import refresh as refresh_friend
            changed=refresh_friend(self,data)or changed
            from .shops import refresh_due
            from .economy import reward_settings
            data['privateVoucherExpiryMinute']=reward_settings(self)['voucherExpiryMinute']
            from .daily_vouchers import refresh as refresh_daily_vouchers
            changed=refresh_daily_vouchers(data,self)or changed
            changed=refresh_due(data,store=self)or changed
            from .tasks import refresh as refresh_tasks
            changed=refresh_tasks(self,data)or changed
            from .arena import refresh as refresh_arena
            changed=refresh_arena(self,data)or changed
            from .arena3v3 import refresh as refresh_three
            changed=refresh_three(self,data)or changed
            from .guild import refresh as refresh_guild
            changed=refresh_guild(self,data)or changed
            from .bosses import refresh as refresh_bosses
            changed=refresh_bosses(self,data)or changed
            from .practice import refresh as refresh_practice
            changed=refresh_practice(self,data)or changed
            from .eye import refresh as refresh_eye
            changed=refresh_eye(self,data)or changed
            from .endless import refresh as refresh_endless
            changed=refresh_endless(data)or changed
            from .expedition import refresh as refresh_expedition
            changed=refresh_expedition(data)or changed
            from .commerce import refresh as refresh_commerce
            changed=refresh_commerce(data,self)or changed
            from .summon_wish import refresh as refresh_summon_wish
            changed=refresh_summon_wish(self,data)or changed
            from .activities import refresh as refresh_activities
            changed=refresh_activities(self,data)or changed
            from .tournaments import refresh as refresh_tournaments
            changed=refresh_tournaments(self,data)or changed
            from .top_arena import refresh as refresh_top
            changed=refresh_top(data)or changed
            from .resources import refresh as refresh_resources
            changed=refresh_resources(self,data)or changed
            from .guild_wars import refresh as refresh_wars
            changed=refresh_wars(self,data)or changed
            from .island import refresh as refresh_island
            changed=refresh_island(self,data)or changed
            from .cooperative import refresh as refresh_cooperative
            changed=refresh_cooperative(self,data)or changed
            from .time_peak import refresh as refresh_time_peak
            refresh_time_peak(data)
        if before_refresh!=fingerprint(data):self.save(data)
        from .lobby import refresh as refresh_lobby
        if refresh_lobby(self,data):self.save(data)
        return data
    def player_for_response(self,account):
        """Refresh task counters after a synchronous inventory/team action.

        The action already ran the full player refresh in its transaction. Read
        the committed result and refresh only task state, including counters
        recorded by its audit, before constructing the response.
        """
        with self.transaction():
            row=self.db.execute('SELECT data FROM players WHERE account=?',(account,)).fetchone()
            if not row:return None
            data=json.loads(row['data'])
            from .tasks import refresh
            from .liveops import apply_custom
            from .state import fingerprint
            before_events=fingerprint((data['activity']['map'],data.get('privateManagedEventIds',[])))
            changed=refresh(self,data)
            apply_custom(self,data)
            if changed or before_events!=fingerprint((data['activity']['map'],data.get('privateManagedEventIds',[]))):self.save(data)
            return data
    def create_player(self,account,name):
        from .profile import new_profile
        if not isinstance(name,str) or not 1<=len(name)<=20:raise ValueError('Tên nhân vật 1–20 ký tự')
        with self.transaction():
            existing=self.player(account)
            if existing:return existing
            username=self.db.execute('SELECT name FROM accounts WHERE id=?',(account,)).fetchone()[0]
            cur=self.db.execute("INSERT INTO players(account,data) VALUES(?,'{}')",(account,))
            profile=new_profile(cur.lastrowid,account,name,username);self.save(profile)
            self.audit('create_player',{'player':profile['id'],'account':account})
            self.audit('starter_tickets',{'player':profile['id'],'items':{'119':1,'120':1}})
            from .state import refresh_time
            from .tasks import refresh
            from .daily_vouchers import refresh as refresh_daily_vouchers
            refresh_time(profile);refresh(self,profile);refresh_daily_vouchers(profile,self)
            from .activities import refresh as refresh_activities
            refresh_activities(self,profile);self.save(profile)
            return profile
    def save(self,player):
        if not self.db.in_transaction:
            with self.transaction():return self.save(player)
        prior=self.db.execute('SELECT data FROM players WHERE id=?',(player['id'],)).fetchone()
        if prior:
            spent=player.get('costGem',0)-json.loads(prior[0]).get('costGem',0)
            if spent>0:self.record_event_metric(player['id'],'gem_spent',spent)
        self.db.execute('UPDATE players SET data=? WHERE id=?',(json.dumps(player,ensure_ascii=False),player['id']))
    def record_event_metric(self,player,metric,amount):
        if amount>0:self.db.execute('INSERT INTO event_metrics(player,metric,amount,created)VALUES(?,?,?,?)',(player,metric,amount,int(time.time())))
    def redeem(self,player,code,return_counts=False):
        with self.transaction():
            row=self.db.execute('SELECT * FROM giftcodes WHERE code=?',(code,)).fetchone()
            if not row or row['expires']<time.time():raise ValueError('Giftcode không tồn tại hoặc hết hạn')
            from .liveops import record
            config=record(self,'giftcode:'+code)
            if not config.get('enabled',True):raise ValueError('Giftcode đã tạm dừng')
            count=self.db.execute('SELECT count(*) FROM redemptions WHERE code=?',(code,)).fetchone()[0]
            if count>=row['max_uses']:raise ValueError('Giftcode đã hết lượt')
            # Load state inside the transaction, never trust a cached client profile.
            data=json.loads(self.db.execute('SELECT data FROM players WHERE id=?',(player,)).fetchone()[0])
            self.db.execute('INSERT INTO redemptions VALUES(?,?)',(code,player))
            data['gem']+=row['gem'];counts={'102':row['gem']}if row['gem']else{}
            from .adventure import grant
            for kind,n in grant(data,config.get('rewards',[])).items():counts[kind]=counts.get(kind,0)+n
            if config.get('passDays',0):
                from .state import refresh_time,stack_count
                from .daily_vouchers import refresh as refresh_daily_vouchers
                import datetime
                refresh_time(data);now=time.time();zone=datetime.timezone(datetime.timedelta(hours=7));today=datetime.datetime.fromtimestamp(now,zone).replace(hour=0,minute=0,second=0,microsecond=0)
                data['privateVoucherPassUntil']=max(today.timestamp(),data.get('privateVoucherPassUntil',0))+config['passDays']*86400
                refresh_daily_vouchers(data,self)
                from .activities import refresh as refresh_activities
                refresh_activities(self,data)
            self.save(data)
            self.audit('redeem',{'player':player,'code':code,'gem':row['gem']})
            return(data,counts)if return_counts else data
    def notify(self,account,event,data):
        self.db.execute('INSERT INTO notifications(account,event,data) VALUES(?,?,?)',(account,event,json.dumps(data,ensure_ascii=False)))
    def audit(self,action,detail):
        if not self.db.in_transaction:
            with self.transaction():return self.audit(action,detail)
        self.db.execute('INSERT INTO audit(created,action,detail) VALUES(?,?,?)',(int(time.time()),action,json.dumps(detail,ensure_ascii=False)))
        if detail.get('player'):
            if action=='end_smap'and detail.get('star',0)>0:self.record_event_metric(detail['player'],'adventure_wins',1)
            elif action=='skip_smap':self.record_event_metric(detail['player'],'adventure_wins',detail.get('count',0))
            elif action=='gacha':self.record_event_metric(detail['player'],'summon_draws',detail.get('count',0))
        from .tasks import record
        record(self,action,detail)
