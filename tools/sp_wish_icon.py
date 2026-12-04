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

