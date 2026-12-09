"""Focused patches with exact anchors for the recovered client build."""
SOCKET_OLD='''r.FUNS.reqMsgFilter(a);
a = l.decodeData(e, a);
l.log(e, a);
l.receiveCb && l.receiveCb(a);
try {
a.code != l.code.FAIL && n(a);
} catch (e) {
if (!cc.sys.isNative) throw e;
}'''
SOCKET_NEW='''try {
r.FUNS.reqMsgFilter(a);
a = l.decodeData(e, a);
l.log(e, a);
l.receiveCb && l.receiveCb(a);
(a.code != l.code.FAIL || /^logic\\.gmHandler\\./.test(e)) && n && n(a);
} catch (privateResponseError) {
try {
window.DB2PrivateRuntime.reportResponseError(e, privateResponseError);
} catch (privateReportingError) { console.error(privateReportingError); }
}'''
def patch_response_boundary(text):
    if text.count(SOCKET_OLD)!=1:raise ValueError('Unexpected socket response implementation')
    text=text.replace(SOCKET_OLD,SOCKET_NEW,1)
    old='l._request = function(e, a, n) {\nt.request(e, a, function(a) {'
    new='l._request = function(e, a, n) {\nl.timeOut = /(?:\\.challenge(?:Top)?|\\.endSmap|\\.end|\\.pass|\\.battle|\\.fight|\\.finish)$/i.test(e) ? 60 : 10;\nt.request(e, a, function(a) {'
    if text.count(old)!=1:raise ValueError('Unexpected request timeout implementation')
    return text.replace(old,new,1)

def patch_adventure_transport(text):
    changes={
        'h(e._temp.showEntityIdsMap, !1);':'window.DB2_PRIVATE_BATTLE_SEED = e._temp.seed;\nh(e._temp.showEntityIdsMap, !1);',
        's.manualRecordMap = {};\ns.damageMap = {};\ns.usedMap = {};\ns.setSeed(Date.now());\no.smapBattle(e, a, t);':'s.manualRecordMap = {};\ns.damageMap = {};\ns.usedMap = {};\nvar privateBattleSeed = window.DB2_PRIVATE_BATTLE_SEED;\ndelete window.DB2_PRIVATE_BATTLE_SEED;\ns.setSeed(privateBattleSeed || Date.now());\no.smapBattle(e, a, t);',
        'p.endSmap(n, this.statusData.opts.selectIdxs, this.statusData.opts.selectShipIdxs, 0, {}, {}, 0, function(e) {':'p.endSmap(n, this.statusData.opts.selectIdxs, this.statusData.opts.selectShipIdxs, $.seed, $.preManualRecordMap || {}, $.manualRecordMap || {}, c.area.timer.tickNumber, function(e) {'
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected adventure transport implementation')
        text=text.replace(old,new,1)
    return text

def patch_roster_removal(text):
    changes={
        'for (var i in e) {\nthis.roles[i] = e[i];\nthis.roles[i].idx = i;':'for (var i in e) {\nif (!e[i]) { delete this.roles[i]; delete this.md5Map[i]; continue; }\nthis.roles[i] = e[i];\nthis.roles[i].idx = i;',
        'e.team && this.emit(u.EVENT.TEAM, t.values(e.team.roles), e.team.friendshipAttr);':'''if (e.team) {
var privateRemovedRoleIds = [];
for (var privateRoleId in e.team.roles) if (!e.team.roles[privateRoleId]) privateRemovedRoleIds.push(privateRoleId);
if (privateRemovedRoleIds.length) {
var privateRosterScene = require("sceneManager");
var privateRosterCache = privateRosterScene.teamData || {};
for (var privateRemovedIndex = 0; privateRemovedIndex < privateRemovedRoleIds.length; privateRemovedIndex++) {
var privateRemovedRoleId = privateRemovedRoleIds[privateRemovedIndex];
if (privateRosterCache.teamItemMap) delete privateRosterCache.teamItemMap[privateRemovedRoleId];
if (privateRosterCache.roleSceneMap) delete privateRosterCache.roleSceneMap[privateRemovedRoleId];
}
this.emit(u.EVENT.TEAM, t.values(this.team.roles), e.team.friendshipAttr);
privateRosterScene.popToHomeScene && privateRosterScene.popToHomeScene();
} else this.emit(u.EVENT.TEAM, t.values(e.team.roles), e.team.friendshipAttr);
}'''
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected roster removal implementation')
        text=text.replace(old,new,1)
    return text

def patch_arena_transport(text):
    changes={
        'h = d.pkBattleInstant(l.clone(i), l.clone(o)), u = c.ARENA_BACKGROUND_IMG_IDS, p = u[':'h = d.pkBattleInstant(l.clone(i), l.clone(o), e._temp.seed), u = c.ARENA_BACKGROUND_IMG_IDS, p = u[',
        'return e <= l.CONSTS.ROBOT_COUNT;':'return e < 0; // Private NPC IDs are negative; real player IDs start at 1.'
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected arena transport implementation')
        text=text.replace(old,new,1)
    return text

def patch_arena3v3_transport(text):
    old='''p.choose(this.statusData.opts.defenderId, this.data.selectIdxsMap, this.data.selectShipIdxsMap, function(e) {
var n, o, h = e._temp.attackTeam'''
    new='''p.choose(this.statusData.opts.defenderId, this.data.selectIdxsMap, this.data.selectShipIdxsMap, function(e) {
var n = e._temp.seed, o, h = e._temp.attackTeam'''
    if text.count(old)!=1:raise ValueError('Unexpected arena3v3 transport implementation')
    return text.replace(old,new,1)

def patch_guild_membership(text):
    old='u.player.guild.members.push(n);'
    new='if (!t.findWhere(u.player.guild.members, { playerId: n.playerId })) u.player.guild.members.push(n);'
    if text.count(old)!=1:raise ValueError('Unexpected guild member callback implementation')
    return text.replace(old,new,1)

def patch_private_sdk(text):
    changes={
        'emitData: function(e, a, n) {\nif (!r.isNoEmit || e == h.EMIT_TYPE.LOGIN) {':'emitData: function(e, a, n) {\nreturn; // Private build: no native SDK telemetry.\nif (!r.isNoEmit || e == h.EMIT_TYPE.LOGIN) {',
        'pay: function(e, a, n, s) {\nvar o = c.player,':'pay: function(e, a, n, s) {\nvar privatePaymentView = window.__require("baseView");\nvar privateGoods = c.player && c.player.extra.goodsList[e];\nif (!privateGoods || !privateGoods.privateCostGem) { privatePaymentView.removeLoading(); privatePaymentView.addHintPanel("This private server uses in-game gem offers only."); return; }\nprivatePaymentView.addLoading();\nwindow.__require("playerHandler").buyGemGoods(Number(e), privateGoods.privateCostGem, function(privateResult) {\nif (privateResult._temp && privateResult._temp.entityCountMap) privatePaymentView.addRewardEffectPanel(privateResult._temp.entityCountMap);\n});\nreturn;\nvar o = c.player,'
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected private SDK implementation')
        text=text.replace(old,new,1)
    return text

def patch_tail_transport(text):
    changes={
        'k.choose(U, this.data.selectIdxs, this.data.selectShipIdxs, function(e) {':'k.choose(U, this.data.selectIdxs, this.data.selectShipIdxs, function(e) {\nwindow.DB2_PRIVATE_TAIL_SEED = e._temp.seed;',
        's.BOSS_CONFIG = t;\ns.setSeed(Date.now());':'s.BOSS_CONFIG = t;\nvar privateTailSeed = window.DB2_PRIVATE_TAIL_SEED;\ndelete window.DB2_PRIVATE_TAIL_SEED;\ns.setSeed(privateTailSeed || Date.now());'
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected tail transport implementation')
        text=text.replace(old,new,1)
    return text

def patch_boss_transport(text):
    for prefix,key,method in (('$','WORLD_BOSS','bossBattle'),('I','GUILD_BOSS','guildeBossBattle')):
        old=prefix+'.choose(this.data.selectIdxs, this.data.selectShipIdxs, function(e) {'
        if text.count(old)!=1:raise ValueError('Unexpected boss choose implementation')
        text=text.replace(old,old+'\nwindow.DB2_PRIVATE_'+key+'_SEED = e._temp.seed;',1)
        start=text.index('s.'+method+' = function(');end=text.index('s.'+method+'Instant = function(',start)
        section=text[start:end]
        if section.count('s.setSeed(Date.now());')!=1:raise ValueError('Unexpected boss seed implementation')
        section=section.replace('s.setSeed(Date.now());','var privateBossSeed = window.DB2_PRIVATE_'+key+'_SEED;\ndelete window.DB2_PRIVATE_'+key+'_SEED;\ns.setSeed(privateBossSeed || Date.now());')
        text=text[:start]+section+text[end:]
    for mode in ('worldBoss','guildBoss'):
        old='n.request("logic.'+mode+'Handler.challenge", {\nbossHp: e,'
        new='n.request("logic.'+mode+'Handler.challenge", {\nmanualRecordMap: window.__require("battleMain").manualRecordMap || {},\nisAuto: window.__require("battleMain").isAuto,\ntickNumber: window.__require("battle.fightHandler").area.timer.tickNumber,\nbossHp: e,'
        if text.count(old)!=1:raise ValueError('Unexpected boss settlement transport')
        text=text.replace(old,new,1)
    for name,roles,ships in (('e','t','n'),('a','n','i')):
        for field,values in (('attackTeamIndexs',roles),('attackShipIndexs',ships)):
            old=name+'.openInfo.'+field+' = '+name+'.openInfo.'+field+'.concat('+values+');'
            new=name+'.openInfo.'+field+' = '+name+'.openInfo.'+field+'.concat('+values+').filter(function(value, index, all) { return all.indexOf(value) === index; });'
            if text.count(old)!=1:raise ValueError('Unexpected boss roster callback')
            text=text.replace(old,new,1)
    return text

def patch_practice_transport(text):
    for prefix in ('_','y'):
        start=text.index(prefix+'.choose(this.statusData.opts.defenderId, this.data.selectIdxs, this.data.selectShipIdxs, this.statusData.opts.ctime, function(e) {')
        end=text.index('\nbreak;',start);section=text[start:end]
        old='d.practiceBattleInstant(l.clone(i), l.clone(o))'
        if section.count(old)!=1:raise ValueError('Unexpected practice combat transport')
        section=section.replace(old,'d.practiceBattleInstant(l.clone(i), l.clone(o), e._temp.seed)')
        text=text[:start]+section+text[end:]
    return text

def patch_eye_transport(text):
    start=text.index('P.choose(this.statusData.opts.rank, this.data.selectIdxs, this.data.selectShipIdxs, function(e) {')
    end=text.index('\nbreak;',start);section=text[start:end];old='d.pkBattleInstant(l.clone(i), l.clone(o))'
    if section.count(old)!=1:raise ValueError('Unexpected eye combat transport')
    section=section.replace(old,'d.pkBattleInstant(l.clone(i), l.clone(o), e._temp.seed)')
    return text[:start]+section+text[end:]

def patch_endless_transport(text):
    old='''this.statusData.opts.isEndless || this.statusData.opts.isFruitMap || this.statusData.opts.isStarSignMap ? A.begin(this.statusData.opts.smapId, this.statusData.opts.bmapId, function() {
h([], r.statusData.opts.isEndless, r.statusData.opts.isFruitMap, r.statusData.opts.isStarSignMap);
}) : C.beginSmap'''
    new='''this.statusData.opts.isEndless || this.statusData.opts.isFruitMap || this.statusData.opts.isStarSignMap ? A.begin(this.statusData.opts.smapId, this.statusData.opts.bmapId, function(e) {
window.DB2_PRIVATE_BATTLE_SEED = e._temp.seed;
h([], r.statusData.opts.isEndless, r.statusData.opts.isFruitMap, r.statusData.opts.isStarSignMap);
}, this.data.selectIdxs, this.data.selectShipIdxs) : C.beginSmap'''
    if text.count(old)!=1:raise ValueError('Unexpected endless selector implementation')
    text=text.replace(old,new,1)
    old='''t.begin = function(e, a, t) {
n.request("logic.endlessHandler.begin", {
smapId: e,'''
    new='''t.begin = function(e, a, t, i, r) {
n.request("logic.endlessHandler.begin", {
teamIndexs: i,
shipIdxs: r,
smapId: e,'''
    if text.count(old)!=1:raise ValueError('Unexpected endless begin transport')
    return text.replace(old,new,1)

def patch_expedition_transport(text):
    for case,six in (('n.EXPEDITION_ATTACK_TEAM',False),('n.SIX_EXPEDITION_ATTACK_TEAM',True)):
        start=text.index('case '+case+':');end=text.index('\nbreak;',start);section=text[start:end]
        old='''s.preload(x, function() {
K.pushScene(K.NAME.BATTLE_SCENE, V);
});'''
        new='''s.addLoading();
window.__require("socket").request("logic.privateHandler.beginExpedition", {
isSix: %s, teamIndexs: r.data.selectIdxs, shipIdxs: r.data.selectShipIdxs
}, function(privateExpeditionStart) {
window.DB2_PRIVATE_EXPEDITION_SEED = privateExpeditionStart._temp.seed;
V.team1 = privateExpeditionStart._temp.team1;
V.team2 = privateExpeditionStart._temp.team2;
s.preload(x, function() { K.pushScene(K.NAME.BATTLE_SCENE, V); });
});'''%('true'if six else 'false')
        if section.count(old)!=1:raise ValueError('Unexpected expedition start selector')
        text=text[:start]+section.replace(old,new,1)+text[end:]
    start=text.index('s.expeditionBattle = function(');end=text.index('s.pkBattleInstant = function(',start);section=text[start:end]
    if section.count('s.setSeed(Date.now());')!=1:raise ValueError('Unexpected expedition seed implementation')
    section=section.replace('s.setSeed(Date.now());','s.manualRecordMap = {};\nvar privateExpeditionSeed = window.DB2_PRIVATE_EXPEDITION_SEED;\ndelete window.DB2_PRIVATE_EXPEDITION_SEED;\ns.setSeed(privateExpeditionSeed || Date.now());')
    text=text[:start]+section+text[end:]
    for name in ('expedition','sixExpedition'):
        old='n.request("logic.'+name+'Handler.challenge", {\nselfHpMap: e,'
        new='n.request("logic.'+name+'Handler.challenge", {\nseed: window.__require("battleMain").seed,\nmanualRecordMap: window.__require("battleMain").manualRecordMap || {},\ntickNumber: window.__require("battle.fightHandler").area.timer.tickNumber,\nselfHpMap: e,'
        if text.count(old)!=1:raise ValueError('Unexpected expedition result transport')
        text=text.replace(old,new,1)
    old='[ n.BATTLE_TYPE.SMAP, n.BATTLE_TYPE.TAIL, n.BATTLE_TYPE.BOSS, n.BATTLE_TYPE.GUILD_BOSS ]'
    new='[ n.BATTLE_TYPE.SMAP, n.BATTLE_TYPE.TAIL, n.BATTLE_TYPE.BOSS, n.BATTLE_TYPE.GUILD_BOSS, n.BATTLE_TYPE.EXPEDITION ]'
    if text.count(old)!=2:raise ValueError('Unexpected expedition manual history boundaries')
    return text.replace(old,new)

def patch_sp_hundred(text):
    """Show the existing 100-ticket SP wish action whenever tickets suffice."""
    old='$e.active = i.reachMap.spWishGemTimes >= i.costGemMaxTiems && be >= 100 && S.scorePointShowHundredBt;'
    new='$e.active = be >= 100 && S.scorePointShowHundredBt;'
    if new not in text:
        if text.count(old)!=1:raise ValueError('Unexpected SP hundred button')
        text=text.replace(old,new,1)
    old='case C.HUNDRED:\nt = T.spWishHundred;\ns = this.advancedSpine;'
    new='case C.HUNDRED:\nt = T.spWishHundred;\nn = 100;\ni = 100;\ns = this.advancedSpine;'
    if new not in text:
        if text.count(old)!=1:raise ValueError('Unexpected SP hundred action')
        text=text.replace(old,new,1)
    old='this.selectPointInfo.receivedScoreMap[L[4]]'
    new='this.selectPointInfo.receivedScoreMap[L[L.length - 1]]'
    if new not in text:
        if text.count(old)!=1:raise ValueError('Unexpected recruitment reset condition')
        text=text.replace(old,new,1)
    return text

def patch_private_vouchers(text):
    old='c.moneyTicketId = 2;'
    if text.count(old)!=1:raise ValueError('Unexpected voucher configuration')
    text=text.replace(old,old+'\nc.moneyTicket2Id = 1;',1)
    return patch_optional_vip_gifts(patch_voucher_labels(text))

def patch_optional_vip_gifts(text):
    old='var a = r.player.activity.map.upgradeVip, i = s.vip.findOneBy("level", e)'
    new='var a = r.player.activity.map.upgradeVip || { name: "upgradeVip", rewards: [] }, i = s.vip.findOneBy("level", e)'
    if text.count(old)!=1:raise ValueError('Unexpected VIP gift generator')
    return text.replace(old,new,1)

def patch_voucher_labels(text):
    old='r.battleDataMd5 = r.genBattleMd5();'
    new='''[1, 2].forEach(function(privateVoucherId) {
var privateVoucher = r.entity.findById(privateVoucherId);
privateVoucher.kindName = privateVoucher._kindName = privateVoucherId === 1 ? "Daily local voucher" : "Local voucher";
privateVoucher.desc = privateVoucher._desc = privateVoucherId === 1 ? "For local game offers only. Expires at server midnight. No real money value." : "For local game offers only. No real money value.";
});
r.battleDataMd5 = r.genBattleMd5();'''
    if text.count(old)!=1:raise ValueError('Unexpected data translation boundary')
    return text.replace(old,new,1)

def patch_activity_callbacks(text,module=None):
    groups={'activityPanel':{'S.fillTaskActive(a.activityName, function() {':'S.fillTaskActive(a.activityName, 2, function() {'},'dreamExtActivityPanel':{
        'curPoint: he,\nmaxPoint: ue':'activityName: n.name,\ncurPoint: he,\nmaxPoint: ue',
        'k.fillLoginTopUp(function() {':'k.fillLoginTopUp(a.activityName, function() {',
        'd.ACTIVITY.FUNS.getBuySpActiveCostGem(ue - he)':'d.ACTIVITY.FUNS.getBuyReachValCostGem(ue - he, 50)',
        'd.ACTIVITY.FUNS.getBuySpActiveCostGem(a.maxPoint - a.curPoint)':'d.ACTIVITY.FUNS.getBuyReachValCostGem(a.maxPoint - a.curPoint, 50)'
    }}
    if module is not None and module not in groups:raise ValueError('Unknown activity module')
    for name,changes in groups.items():
        if module is not None and name!=module:continue
        for old,new in changes.items():
            if text.count(old)==0:
                lzd={
                    'S.fillTaskActive(a.activityName, function() {':('S.fillTaskActive(t.activityName, function() {','S.fillTaskActive(t.activityName, 2, function() {'),
                    'curPoint: he,\nmaxPoint: ue':('curPoint: de,\nmaxPoint: pe','activityName: i.name,\ncurPoint: de,\nmaxPoint: pe'),
                    'k.fillLoginTopUp(function() {':('g.fillLoginTopUp(function() {','g.fillLoginTopUp(t.activityName, function() {'),
                    'd.ACTIVITY.FUNS.getBuySpActiveCostGem(ue - he)':('d.ACTIVITY.FUNS.getBuySpActiveCostGem(pe - de)','d.ACTIVITY.FUNS.getBuyReachValCostGem(pe - de, 50)'),
                    'd.ACTIVITY.FUNS.getBuySpActiveCostGem(a.maxPoint - a.curPoint)':('d.ACTIVITY.FUNS.getBuySpActiveCostGem(t.maxPoint - t.curPoint)','d.ACTIVITY.FUNS.getBuyReachValCostGem(t.maxPoint - t.curPoint, 50)')}
                old,new=lzd.get(old,(old,new))
            if text.count(old)!=1:raise ValueError('Unexpected activity callback implementation')
            text=text.replace(old,new,1)
    return text

def patch_dream_state(text):
    changes={
        'var r = this.readServerData("playerPosData");\ne.curPos <= 0':'''var r = null;
this.saveServerDate("_multiple", e.multiple || 1);
this.saveServerDate("_bye", !!e.skip);
this.saveServerDate("_hasItPassed", !1);
this.saveServerDate("_onNextLap", 0);
this.saveServerDate("_reversal", !1);
e.curPos <= 0''',
        'dreamCoin: 0,\nticket: 10,\nticketGold: 5':'dreamCoin: i.player.bag.getItemCount(93),\nticket: i.player.bag.getItemCount(94),\nticketGold: i.player.bag.getItemCount(95)',
        'if (a.entityCountMap.length > 0) {':'if (a.entityCountMap && a.entityCountMap.length > 0) {',
        'a._serverEvent = r;\ni && i(t);':'''a._serverEvent = r;
if (e._temp && typeof e._temp.fromPos === "number") {
a.index = e._temp.fromPos;
a._multiple = e._temp.stepMultiplier || 1;
a._bye = !!e._temp.skipReward;
}
i && i(t);''',
        'e._serverEvent = i;\na && a();':'''e._serverEvent = i;
if (t._temp && typeof t._temp.fromPos === "number") {
e.index = t._temp.fromPos;
e._bye = !!t._temp.skipReward;
}
a && a();''',
        '''l.setAnimation(0, c || "action", !1) && l.setCompleteListener(function(e) {
if ((e.animation ? e.animation.name : "") === c) {
o.node.active = !0;
o.string = n.t("前进$1步", [ t ]);
a.judge();
a.manorComponent.playerMoveToPlaceById(s);
a.index = s;
}
});''':'''if (a._inAuto) {
// Auto uses the authoritative server result and skips the die and path tweens.
a.judge();
a.manorComponent.initThePlayerByTiledID(s, a.manorComponent.getPlayerPosData());
a.index = s;
var privateDreamTile = null;
for (var privateDreamIndex = 0; privateDreamIndex < a.manorComponent._tiledObj.length; privateDreamIndex++) {
if (Number(a.manorComponent._tiledObj[privateDreamIndex].id) === s) { privateDreamTile = a.manorComponent._tiledObj[privateDreamIndex]; break; }
}
a.manorComponent.onClickClearTouchData_();
if (a.allEntityCountMap && a.entityCountMap && a.entityCountMap.length) {
for (var privateDreamRewardIndex = 0; privateDreamRewardIndex < a.entityCountMap.length; privateDreamRewardIndex++) a.allEntityCountMap.push(a.entityCountMap[privateDreamRewardIndex]);
a.entityCountMap = null;
}
a.onMoveEnd(privateDreamTile || {});
} else {
l.setAnimation(0, c || "action", !1) && l.setCompleteListener(function(e) {
if ((e.animation ? e.animation.name : "") === c) {
o.node.active = !0;
o.string = n.t("前进$1步", [ t ]);
a.judge();
a.manorComponent.playerMoveToPlaceById(s);
a.index = s;
}
});
}'''
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected dream state implementation')
        text=text.replace(old,new,1)
    return text

def patch_resource_transport(text):
    old='''m = g.buildBattleTeam(d.playerId, d.ships, d.roles), p = g.buildBattleTeam(h.playerId, h.ships, h.roles), _ = t.pkBattleInstant(a.clone(m), a.clone(p))'''
    new='''m = g.buildBattleTeam(d.playerId, d.ships, d.roles, null, e._temp.battleInfo.hpMap), p = g.buildBattleTeam(h.playerId, h.ships, h.roles, null, e._temp.battleInfo.targetHpMap), _ = t.pkBattleInstant(a.clone(m), a.clone(p), e._temp.battleInfo.seed)'''
    if text.count(old)!=1:raise ValueError('Unexpected resource battle start')
    text=text.replace(old,new,1)
    old='''var n = a.attackTeam, o = a.defenseTeam, l = s.buildBattleTeam(n.playerId, n.ships, n.roles), c = s.buildBattleTeam(o.playerId, o.ships, o.roles);'''
    new='''var n = a.attackTeam, o = a.defenseTeam, l = s.buildBattleTeam(n.playerId, n.ships, n.roles, null, a.hpMap), c = s.buildBattleTeam(o.playerId, o.ships, o.roles, null, a.targetHpMap);'''
    if text.count(old)!=1:raise ValueError('Unexpected resource report replay')
    text=text.replace(old,new,1)
    old='''this._updateCDSchedule = this._updateCDSchedule || function() {
if (0 != e.moveCD || 0 != e.getRewardCD) {
e.moveCD -= 1;
e.moveCD = e.moveCD < 0 ? 0 : e.moveCD;
e.getRewardCD -= 1;
e.getRewardCD = e.getRewardCD < 0 ? 0 : e.getRewardCD;
this.updateBattle_();'''
    new='''this._updateCDSchedule = this._updateCDSchedule || function() {
var e = h.player.extra.allServerBattle, privatePreviousRewardCd = e.getRewardCD;
if (0 != e.moveCD || 0 != e.getRewardCD) {
e.moveCD = Math.max(0, Math.ceil((h.tTime(e.moveAt || 0) - Date._now()) / 1000));
e.getRewardCD = Math.max(0, Math.ceil((h.tTime(e.rewardAt || 0) - Date._now()) / 1000));
this.updateBattle_();
if (privatePreviousRewardCd > 0 && e.getRewardCD === 0) this.autoUpdateCD_();'''
    if text.count(old)!=1:raise ValueError('Unexpected resource cooldown implementation')
    return text.replace(old,new,1)

def patch_tournament_controls(text,module=None):
    changes={'worshipRankPanel':{'WORSHIP_BATTLE: 3\n};\nd.genData':'WORSHIP_BATTLE: 3,\nDOUBLE_BATTLE: 4\n};\nd.genData'},'arena3v3Scene':{'onPlay_: function(e) {\nvar a = e.target.data;\nr.addLoading();\nu.report':'onPlay_: function(e) {\nvar a = e.target.data;\nif (!a || !a.reportId) { r.addHintPanel(m.t("No battle report for this slot.")); return; }\nr.addLoading();\nu.report'}}
    if module is not None and module not in changes:raise ValueError('Unknown tournament control module')
    for name,replacements in changes.items():
        if module is not None and module!=name:continue
        for old,new in replacements.items():
            if text.count(old)!=1:raise ValueError('Unexpected tournament control implementation')
            text=text.replace(old,new,1)
    return text

def patch_guild_war_transport(text):
    for mode,alias in (('newGuildBattle','b'),('activityGuildBattle','v')):
        begin=text.index(alias+'.choose(this.statusData.opts.defenderId, this.data.selectIdxs, this.data.selectShipIdxs, function(e) {')
        end=text.index('\nbreak;',begin);section=text[begin:end];old='d.pkBattleInstant(l.clone(i), l.clone(o))'
        if section.count(old)!=1:raise ValueError('Unexpected guild war replay')
        section=section.replace(old,'d.pkBattleInstant(l.clone(i), l.clone(o), e._temp.seed)',1)
        old=alias+'.challenge(r.statusData.opts.defenderId, d.diedNum, function() {\nm.player.extra.'+mode+'.battleInfo.attackTimes--;'
        new=alias+'.challenge(r.statusData.opts.defenderId, d.diedNum, function(e) {\nm.player.extra.'+mode+'.battleInfo.attackTimes = e._temp.attackTimes;'
        if section.count(old)!=1:raise ValueError('Unexpected guild war attempt callback')
        section=section.replace(old,new,1);text=text[:begin]+section+text[end:]
    return text


def patch_island_transport(text):
    changes={
        'h = d.islandBattleInstant(l.clone(i), l.clone(o)),':'h = d.islandBattleInstant(l.clone(i), l.clone(o), e._temp.seed),',
        's = l.ISLAND.FUNS.getAreaId(e.playerId),':'s = l.ISLAND.FUNS.getAreaId(e.playerLevel),'
    }
    for old,new in changes.items():
        if old=='s = l.ISLAND.FUNS.getAreaId(e.playerId),' and text.count(old)==0:
            old,new='r = l.ISLAND.FUNS.getAreaId(e.playerId),','r = l.ISLAND.FUNS.getAreaId(e.playerLevel),'
        if text.count(old)!=1:raise ValueError('Unexpected island transport/formula implementation')
        text=text.replace(old,new,1)
    return text


def patch_cooperative_transport(text):
    # Let original consumers run on their old object, then install authoritative
    # state, so their local ++/--/array concatenation cannot apply twice.
    for mode in ('teamBattle','prestigeBattle'):
        begin=text.index(mode+'Handler: [ function(');end=text.index('cc._RF.pop();',begin)
        part=text[begin:end]
        part=part.replace('var t = a.exports, n = e("socket");','var t = a.exports, n = e("socket"), privateCooperativeServer = e("serverMain");',1)
        import re
        pattern=r'(\}, function\(([a-z])\) \{\n)([a-z]) && \3\(\2\);'
        def replace(m):
            arg,cb=m.group(2),m.group(3)
            return m.group(1)+'try { '+cb+' && '+cb+'('+arg+'); } finally { if ('+arg+'._temp && '+arg+'._temp.canonicalState) privateCooperativeServer.player.extra.'+mode+' = '+arg+'._temp.canonicalState; }'
        part,n=re.subn(pattern,replace,part)
        if n!=(13 if mode=='teamBattle'else 12):raise ValueError('Unexpected cooperative callbacks: '+mode+' '+str(n))
        text=text[:begin]+part+text[end:]
    changes={
        'for (var a, o, d = e._temp.attackTeamInfo,':'for (var a = e._temp.seed, o, d = e._temp.attackTeamInfo,',
        'for (var k, f, b = {}, v = {}, S = {}, T = 1, M = {};':'for (var k = e._temp.seed, f, b = {}, v = {}, S = {}, T = 1, M = {};',
        'i = e.guildId == c.player.guildId, r = [];':'i = !!e.guildId && e.guildId == c.player.guildId, r = [];',
        'i.defenseTimesLabel.string = e.remainingPracticeTimes;':'i.defenseTimesLabel.string = i.data.remainingPracticeTimes;'
    }
    for old,new in changes.items():
        if text.count(old)!=1:raise ValueError('Unexpected cooperative scene anchor: '+old)
        text=text.replace(old,new,1)
    return text

def patch_time_peak_transport(text):
    begin=text.index('case n.TIME_PEAK_ATTACK_TEAM:\ns.addLoading();')
    end=text.index('\n}\n}\n} else s.addHintPanel',begin)
    replacement='''case n.TIME_PEAK_ATTACK_TEAM:
s.addLoading();
window.__require("socket").request("logic.privateHandler.beginTimePeak", { smapId:r.statusData.opts.smapId, teamIndexs:r.data.selectIdxs, shipIdxs:r.data.selectShipIdxs }, function(privateData) {
var privatePeak = privateData._temp;
window.DB2_PRIVATE_TIME_PEAK_SEED = privatePeak.seed;
var privateKinds = t.map(privatePeak.team1.roles.concat(privatePeak.team2.roles), function(role) { return role.kindId; });
var privatePreload = F.getPreLoadInfos(privateKinds, r.statusData.opts.bgImgId);
s.preload(privatePreload, function() {
K.pushScene(K.NAME.BATTLE_SCENE, {team1:privatePeak.team1,team2:privatePeak.team2,battleType:c.BATTLE_TYPE.TIME_PEAK,opts:{selectIdxs:r.data.selectIdxs,selectShipIdxs:r.data.selectShipIdxs,smapId:r.statusData.opts.smapId,bgImgId:r.statusData.opts.bgImgId}});
});
});'''
    text=text[:begin]+replacement+text[end:]
    begin=text.index('timePeakHandler: [ function(');end=text.index('cc._RF.pop();',begin);part=text[begin:end]
    old='challengerMpMap: r,\nisWin: s\n'
    new='''challengerMpMap: r,
isWin: s,
seed: window.DB2_PRIVATE_TIME_PEAK_SEED,
manualRecordMap: window.__require("battleMain").manualRecordMap || {},
tickNumber: window.__require("battle.fightHandler").area.timer.tickNumber
'''
    if part.count(old)!=1:raise ValueError('Unexpected Time Peak challenge payload')
    part=part.replace(old,new);text=text[:begin]+part+text[end:]
    begin=text.index('s.timePeakBattle = function(');end=text.index('cc._RF.pop();',begin);part=text[begin:end]
    if part.count('s.setSeed(Date.now());')!=1:raise ValueError('Unexpected Time Peak seed')
    part=part.replace('s.setSeed(Date.now());','s.setSeed(window.DB2_PRIVATE_TIME_PEAK_SEED);');text=text[:begin]+part+text[end:]
    # Borrowed heroes remain local to this mode; they are not inserted into the
    # persistent roster and cannot be spent by other handlers.
    old='var i = m.player, r = i.id, s = B.clone(i.team.roles), l = i.bag.getItemByType(u.CONSTS.ENTITY_TYPE.SHIP);'
    new=old+'\nif (a === F.TYPE.TIME_PEAK_ATTACK_TEAM && i.timePeak) t.extend(s, B.clone(i.timePeak.borrowedRoleMap));'
    if text.count(old)!=1:raise ValueError('Unexpected Time Peak selector roster')
    text=text.replace(old,new,1)
    old='n && n.smapId && !n.isEndless && !n.isPursuit && (I = o.smap.findById(n.smapId).bmapId);'
    new='n && n.smapId && a !== F.TYPE.TIME_PEAK_ATTACK_TEAM && !n.isEndless && !n.isPursuit && (I = o.smap.findById(n.smapId).bmapId);'
    if text.count(old)!=1:raise ValueError('Unexpected normal-map lookup in Time Peak selector')
    return text.replace(old,new,1)

def patch_eng_ui_repairs(text):
    """Repair actual VIP/push lifecycle and add entitled private GM entry points."""
    def module_replace(name,old,new):
        nonlocal text
        start=text.index(name+': [ function(');end=text.index('cc._RF.pop();',start);part=text[start:end]
        if part.count(old)!=1:raise ValueError('Unexpected '+name+' UI repair anchor')
        text=text[:start]+part.replace(old,new,1)+text[end:]
    module_replace('topUpPanel','this.isFadeIn = !0;','this.isFadeIn = !0;\nthis.update_();')
    module_replace('baseView','g.addRewardEffectPanel = function(a, t, n, r) {','g.addRewardEffectPanel = function(a, t, n, r) {\nif (!a || Object.keys(a).length === 0) return;')
    module_replace('bagScene','e.chatSkinIds && i.addHintPanel(g.t("解锁了新的聊天对话框"));','e.titleInfoMap && i.addHintPanel(window.DB2PrivateI18n.t("bag.titleUnlocked"));\ne.frameIds && i.addHintPanel(window.DB2PrivateI18n.t("bag.frameUnlocked"));\ne.chatSkinIds && i.addHintPanel(g.t("解锁了新的聊天对话框"));')
    module_replace('endlessRewardPanel','if (!e) return !1;','if (!e || !e.rewards || e.rewards.length < 2 || !s.player.extra || !s.player.extra.goodsList) return !1;')
    module_replace('serverMain','this.player.update(e);','this.player.update(e);\nwindow.DB2PrivateGM && window.DB2PrivateGM.refresh();')
    module_replace('serverMain','if (e.level) {','if (e.level && !(e._temp && /(?:gmHandler\\.setPlayer|admin\\.sync)$/.test(e._temp.route || ""))) {')
    return text

def patch_box_quantities(text):
    def replace(name,old,new,expected=1):
        nonlocal text
        start=text.index(name+': [ function(');end=text.index('cc._RF.pop();',start);part=text[start:end]
        if part.count(old)!=expected:raise ValueError('Unexpected '+name+' box quantity anchor: '+old[:45])
        text=text[:start]+part.replace(old,new)+text[end:]
    replace('rewardPanel','h.scrollviewFadeIn(this.scrollView.node);','h.scrollviewFadeIn(this.scrollView.node);\nwindow.DB2PrivateBox && window.DB2PrivateBox.attach(this);')
    replace('rewardPanel','this.useCountlabel.string = this.data.useCount || 1;','this.useCountlabel.string = this.data.useCount || 1;\nwindow.DB2PrivateBox && window.DB2PrivateBox.refresh(this);',2)
    replace('rewardPanel','} else this.selectBagIdxs = t.without(this.selectBagIdxs, n.idx);','} else this.selectBagIdxs = t.without(this.selectBagIdxs, n.idx);\nwindow.DB2PrivateBox && window.DB2PrivateBox.refresh(this);')
    replace('rewardPanel','b.idx = Number(f);','b.privateRewardCount = y.count;\nb.idx = Number(f);')
    replace('rewardPanel','v.idx = Number(f);','v.privateRewardCount = y.count;\nv.idx = Number(f);')
    replace('rewardPanel','return {\ntitle: e,\nitemItems: r,\ncb: n\n};','for (var privateRewardIdx = 0; privateRewardIdx < r.length; privateRewardIdx++) r[privateRewardIdx].privateRewardCount = s[privateRewardIdx].count;\nreturn {\ntitle: e,\nitemItems: r,\ncb: n\n};')
    replace('rewardPanel','if (!r) return null;','if (!r) return null;\nvar privateBoxMeta = window.DB2PrivateI18n && window.DB2PrivateI18n.boxMeta(r);\nvar privateBoxName = privateBoxMeta ? privateBoxMeta.name : r.kindName || o.findEntityById(r.kindId).kindName;')
    replace('rewardPanel','a.selectCount = h, a.count = r.count,','a.selectCount = h, a.count = r.count, a.boxName = privateBoxName,')
    for item_module in ('itemItem','itemItem2'):
        replace(item_module,'u.kindName = e.kindName;\nu.desc = e.desc;', 'var privateMeta=window.DB2PrivateI18n && window.DB2PrivateI18n.boxMeta(e);\nu.kindName = privateMeta ? privateMeta.name : e.kindName;\nu.desc = privateMeta ? privateMeta.desc : e.desc;')
        replace(item_module,'var g = u.extra && u.extra.selectCount, p = null;', 'var privateMeta=window.DB2PrivateI18n && window.DB2PrivateI18n.boxMeta(e); if (privateMeta) { u=r.clone(u); u.kindName=privateMeta.name; u.desc=privateMeta.desc; }\nif (u.type == o.CONSTS.ENTITY_TYPE.BOX && window.DB2PrivateBox) { u = r.clone(u); u.desc = window.DB2PrivateBox.describe(u.extra, u.desc); }\nvar g = u.extra && u.extra.selectCount, p = null;')
    replace('bagScene','i.addRewardPanel(s, r);','i.addRewardPanel(s, r, null, t.name, false, { bagIndex: t._item.idx, count: t.count, selectCount: n.selectCount || 0, isExchange: !!n.isExchange });')
    replace('baseView','g.addRewardPanel = function(a, t, n, i, r) {','g.addRewardPanel = function(a, t, n, i, r, privateBoxInfo) {')
    replace('baseView','c.boxName = i;','c.boxName = i;\nc.privateBoxInfo = privateBoxInfo;')
    replace('baseView','var r = e("rewardPanel").genData2(a);','var r = e("rewardPanel").genData2(a);\nif (!r) { this.removePanel(n); this.addHintPanel(window.DB2PrivateI18n.t("box.unavailable")); return; }')
    replace('rewardEffectPanel','u.getChildByName("role_item").getComponent("roleItem").update_(m);','u.getChildByName("role_item").getComponent("roleItem").update_(m);\nu.data = { privateRewardCount: h.count };')
    replace('rewardEffectPanel','g.getComponent("itemItem").update_(p);','g.getComponent("itemItem").update_(p);\ng.data = { privateRewardCount: h.count };')
    replace('rewardEffectPanel','l.instance && l.instance.node.active && this.scheduleOnce(function() {','window.DB2PrivateBox && window.DB2PrivateBox.attachEffect(this);\nl.instance && l.instance.node.active && this.scheduleOnce(function() {')
    replace('exchangeBoxPanel','count: a[u] || 0,','count: a[u] || 0,\nprivateRewardCount: c[u].count,')
    replace('exchangeBoxPanel','r.replaceLabel(this.descRichText, [ o, a.canUseCount ]);','r.replaceLabel(this.descRichText, [ o, a.canUseCount ]);\nwindow.DB2PrivateBox && window.DB2PrivateBox.attachExchange(this);')
    return text


def patch_private_startup(text):
    start=text.index('logoScene: [ function(');begin=text.index('next_: function next_() {',start);end=text.index('next2_: function() {',begin)
    return text[:begin]+'next_: function next_() {\nvar self = this;\nsdkApi.next = null;\nbaseView.removeLoading();\nbaseView.addLoading(window.DB2PrivateI18n.t("connection.loading"), !0);\nwindow.DB2PrivateConnection.probe(serverMain.url, function(error, data) {\nbaseView.removeLoading();\nwindow.DB2_PRIVATE_CONNECTION_ERROR = error || null;\nif (!error) { serverMain.clientConfig = data; window.DB2PrivateServerConfig && window.DB2PrivateServerConfig.apply(data); buildExt.inReview = false; serverConfig.MSG_CRYPTO = !1; }\nself.next2_();\n});\n},\n'+text[end:]


def patch_private_recovery(text):
    if 'DB2PrivateConnection.isNetworkMessage(e)' in text:return text
    candidates=['g.addMessageBox = function(e, a, t, n, i, r, o, s) {','g.addMessageBox = function(e, a, t, n, i, r, s, o) {']
    matches=[x for x in candidates if text.count(x)==1]
    if len(matches)!=1:raise ValueError('Unexpected message box boundary')
    old=matches[0]
    new=old+'\nif (window.DB2PrivateConnection && window.DB2PrivateConnection.isNetworkMessage(e)) { window.DB2PrivateConnection.recover(e); return; }'
    if text.count(old)!=1:raise ValueError('Unexpected message box boundary')
    return text.replace(old,new,1)
