import tempfile, unittest
from pathlib import Path
from server.storage import Store
from server.admin import Admin
from server.inventory import insert
from server.state import stack_count
from server import activities

class StarSignCustomTests(unittest.TestCase):
 def test_pool_display_draw_tickets_and_chest(self):
  with tempfile.TemporaryDirectory() as tmp:
   store=Store(Path(tmp)/"db"); store.register("tester","password"); p=store.create_player(1,"Tester"); insert(p,61003,10);insert(p,61002,5);before=stack_count(p,119);before_box=stack_count(p,120);store.save(p)
   admin=Admin(store,"x",lambda:[],lambda:None)
   options={"scores":[10],"boxes":[[{"entityId":120,"count":2}]],"pool":[{"entityId":119,"count":3,"weight":1}]}
   admin.mutate({"action":"activity_config","id":"scorePointStarSign","version":0,"enabled":True,"options":options})
   info=store.player(1)["activity"]["scorePointInfoMap"]["scorePointStarSign"]["activityItem"]
   self.assertEqual(info["costMoneyId"],61003);self.assertEqual(info["rdDropListDesc"],"119x3_W1")
   result=activities.handle(store,1,"logic.playerHandler.scorePoint",{"activityName":"scorePointStarSign","times":10})
   self.assertEqual(len(result["_temp"]["dropList"]),10)
   p=store.player(1);self.assertEqual(stack_count(p,61003),0);self.assertEqual(stack_count(p,61002),5);self.assertEqual(stack_count(p,119),before+30)
   activities.handle(store,1,"logic.playerHandler.receiveScorePointBoxReward",{"activityName":"scorePointStarSign","score":10});self.assertEqual(stack_count(store.player(1),120),before_box+2)
   template=next(x for x in admin.templates() if x["id"]=="scorePointStarSign");self.assertEqual(template["options"]["pool"][0]["entityId"],119)
   store.db.close()
