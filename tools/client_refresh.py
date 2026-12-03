"""Refresh authored controls in the pinned BoxInfo clients; preserve gameplay/data."""
import json
from pathlib import Path
from .client_patches import patch_private_startup,patch_private_recovery,patch_sp_hundred
ROOT=Path(__file__).resolve().parents[1]
def guard_home_repeat_callback(source):
 original='Y.updateRepeatReceiveActivityTime(function() {\nl.update_();\n});'
 guarded='Y.updateRepeatReceiveActivityTime(function() {\nif (ne.instance === l && cc.isValid(l.node) && l.node.activeInHierarchy) l.update_();\n});'
 if guarded in source:return source
 if source.count(original)!=1:raise ValueError('Unexpected home repeat-reward callback')
 return source.replace(original,guarded,1)

def fix_sp_zero_level(source):
 original='X.string = Math.floor((z.taskActivePoint || z.taskActivePoint2) / 100);'
 fixed='X.string = Math.floor((z.taskActivePoint == null ? z.taskActivePoint2 : z.taskActivePoint) / 100);'
 if fixed in source:return source
 if source.count(original)!=1:raise ValueError('Unexpected SP pass level implementation')
 return source.replace(original,fixed,1)

def fix_sp_wish_icon(source):
 original='''var le = s.findEntityById(w.entityId), ce = se.getChildByName("item_" + (Number(D) + 1));
if (le.type == u.CONSTS.ENTITY_TYPE.ROLE) {'''
 fixed='''var le = s.findEntityById(w.entityId), ce = se.getChildByName("item_" + (Number(D) + 1));
if (ce) {
var spScale = ce.getChildByName("scale_node"), spRole = spScale && spScale.getChildByName("role_item"), spItem = spScale && spScale.getChildByName("item_item");
if (spRole) spRole.active = le.type == u.CONSTS.ENTITY_TYPE.ROLE;
if (spItem) spItem.active = le.type != u.CONSTS.ENTITY_TYPE.ROLE;
}
if (le.type == u.CONSTS.ENTITY_TYPE.ROLE) {'''
 if fixed in source:return source
 if source.count(original)!=1:raise ValueError('Unexpected SP wish icon implementation')
 return source.replace(original,fixed,1)

def fix_recruit_custom_box_names(source):
 start=source.index('scorePointPanel: [ function(');end=source.index('cc._RF.pop();',start);part=source[start:end]
 old='entityName: l.kindName,'
 new='entityName: u && u.name || l.kindName,'
 if new in part:return source
 if part.count(old)!=1:raise ValueError('Unexpected recruitment reward name')
 return source[:start]+part.replace(old,new,1)+source[end:]

def refresh(old):
 old=fix_recruit_custom_box_names(fix_sp_wish_icon(fix_sp_zero_level(guard_home_repeat_callback(old))))
 # Some shipped scenes omit the first-top-up button entirely. Preserve the
 # remaining home updates when the response refreshes such a scene.
 for source,replacement in [
  ('this.firstTopUpBt.active = t.isShowFirstTopUp && !k.isHideFirstTopUpBt;', 'this.firstTopUpBt && (this.firstTopUpBt.active = t.isShowFirstTopUp && !k.isHideFirstTopUpBt);'),
  ('this.topUpBt.active = !this.firstTopUpBt.active && !1;', 'this.topUpBt && (this.topUpBt.active = !1);'),
  ('s.setMark(this.firstTopUpBt, t.isMarkFirstTopUp);', 'this.firstTopUpBt && s.setMark(this.firstTopUpBt, t.isMarkFirstTopUp);')]:
  if replacement not in old:
   if old.count(source)!=1:raise ValueError('Unexpected home first-top-up implementation')
   old=old.replace(source,replacement,1)
 missing_button='this.triggerTopUpBt.active = !!t.triggerTopUpPanel && !t.triggerTopUpPanel.isExpire && !k.isHideActivityBt;'
 guarded_button='this.triggerTopUpBt && ('+missing_button[:-1]+');'
 if guarded_button not in old:
  if old.count(missing_button)!=1:raise ValueError('Unexpected trigger top-up button implementation')
  old=old.replace(missing_button,guarded_button,1)
 # A ninth War Soul makes the original exact-eight frame checks fail.
 start=old.index('var u = 0, m = t.values(e.soulLevelMap);')
 end=old.index('return {\nkindId:',start)
 frame=old[start:end]
 if frame.count('8 == t.filter(m, function(e)') == 4 and frame.count('8 != t.filter(m, function(e)') == 1:
  frame=frame.replace('8 == t.filter(m, function(e)', '8 <= t.filter(m, function(e)')
  frame=frame.replace('8 != t.filter(m, function(e)', '8 > t.filter(m, function(e)')
 elif frame.count('8 <= t.filter(m, function(e)') != 4 or frame.count('8 > t.filter(m, function(e)') != 1:
  raise ValueError('Unexpected War Soul frame conditions')
 old=old[:start]+frame+old[end:]
 locale='window.DB2_PRIVATE_UI_LOCALES='
 catalog=json.dumps(json.loads((ROOT/'tables/localization/private-ui.json').read_text()),ensure_ascii=False,separators=(',',':'))
 a=old.index(locale);b=old.index('\n// Declarative UI catalogs; use the same saved language as the original client.',a)
 old=old[:a]+locale+catalog+';'+old[b:]
 begin='// Declarative UI catalogs; use the same saved language as the original client.'
 a=old.index(begin);end=old.index('// Private client: persistent engine speed;',a)
 settings='\n'.join((ROOT/'tools'/f'{n}.js').read_text()for n in ['private_i18n','private_ui','private_connection','private_font','private_settings'])+'\n'
 text=old[:a]+settings+old[end:]
 text=patch_sp_hundred(patch_private_recovery(patch_private_startup(text)))
 # The original hundred-draw path bypasses the original new-hero reveal.
 start=text.index('pointScene: [ function(');end=text.index('cc._RF.pop();',start);part=text[start:end]
 old='r.addRewardEffectPanel(e._temp.entityCountMap);'
 new='window.DB2PrivateSummon.showNewHeroes(e, function() { r.addRewardEffectPanel(e._temp.entityCountMap); });'
 if new not in part:
  if part.count(old)!=1:raise ValueError('Unexpected hundred-draw reward panel')
  part=part.replace(old,new,1);text=text[:start]+part+text[end:]
 a=text.index('// Private client: persistent engine speed;');b=text.index('// Authored private-server GM UI.',a)
 text=text[:a]+(ROOT/'tools/private_runtime.js').read_text()+'\n'+(ROOT/'tools/private_farm.js').read_text()+'\n'+(ROOT/'tools/private_next.js').read_text()+'\n'+(ROOT/'tools/private_summon.js').read_text()+'\n'+text[b:]
 a=text.index('// Authored quantity/close controls around the original ENG reward panel and RPCs.');b=text.index('// Private control panel: the shipped archive has no Time Peak scene module.',a)
 text=text[:a]+(ROOT/'tools/private_box.js').read_text()+'\n'+text[b:]
 a=text.index('// Private control panel: the shipped archive has no Time Peak scene module.');b=text.index('window.DB2_PRIVATE_VI=',a)
 extras=(ROOT/'tools/private_time_peak.js').read_text()+'\n'+(ROOT/'tools/private_expedition.js').read_text()+'\n'
 extras+=(ROOT/'tools/private_event_icons.js').read_text()+'\n'+(ROOT/'tools/private_shop_controls.js').read_text()+'\n'
 extras+='window.DB2NativeCompat=function(){'+(ROOT/'server/native_compat.js').read_text()+'};\n'+(ROOT/'tools/private_server_config.js').read_text()+'\n'
 text=text[:a]+extras+text[b:]
 marker='window.DB2_PRIVATE_VI=';a=text.index(marker)+len(marker)
 _,end=json.JSONDecoder().raw_decode(text[a:])
 catalog=json.dumps(json.loads((ROOT/'tables/localization/vi.merged.json').read_text()),ensure_ascii=False,separators=(',',':'))
 return text[:a]+catalog+text[a+end:]
