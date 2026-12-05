def guard_home_repeat_callback(source):
 original='Y.updateRepeatReceiveActivityTime(function() {\nl.update_();\n});'
 guarded='Y.updateRepeatReceiveActivityTime(function() {\nif (ne.instance === l && cc.isValid(l.node) && l.node.activeInHierarchy) l.update_();\n});'
 if guarded in source:return source
 if source.count(original)!=1:raise ValueError('Unexpected home repeat-reward callback')
 return source.replace(original,guarded,1)

def fix_home_optional_buttons(source):
 replacements=[
  ('this.firstTopUpBt.active = t.isShowFirstTopUp && !k.isHideFirstTopUpBt;', 'this.firstTopUpBt && (this.firstTopUpBt.active = t.isShowFirstTopUp && !k.isHideFirstTopUpBt);'),
  ('this.topUpBt.active = !this.firstTopUpBt.active && !1;', 'this.topUpBt && (this.topUpBt.active = !1);'),
  ('s.setMark(this.firstTopUpBt, t.isMarkFirstTopUp);', 'this.firstTopUpBt && s.setMark(this.firstTopUpBt, t.isMarkFirstTopUp);'),
  ('this.triggerTopUpBt.active = !!t.triggerTopUpPanel && !t.triggerTopUpPanel.isExpire && !k.isHideActivityBt;', 'this.triggerTopUpBt && (this.triggerTopUpBt.active = !!t.triggerTopUpPanel && !t.triggerTopUpPanel.isExpire && !k.isHideActivityBt);')]
 for old,new in replacements:
  if new in source:continue
  if source.count(old)!=1:raise ValueError('Unexpected home optional-button implementation')
  source=source.replace(old,new,1)
 return source

