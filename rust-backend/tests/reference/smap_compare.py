"""Compare all map rows, including floors 3701–5000, with the existing backend."""
import json,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]).resolve();sys.path.insert(0,str(root))
from server.profile import table
result=subprocess.run([sys.argv[2],str(root/'tables')],text=True,capture_output=True,check=True)
got=json.loads(result.stdout);want=table('smap');assert got==want
print('Matched',len(got),'smap rows, including 1,300 extended floors')
