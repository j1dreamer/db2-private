import os,subprocess,tarfile,tempfile,unittest
from pathlib import Path

class UpdateVpsTests(unittest.TestCase):
 def run_update(self,fail):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp);base=root/'opt';data=root/'data';conf=root/'server.env';base.mkdir();data.mkdir();(data/'game.sqlite3').write_text('saved');conf.write_text('DB2_BIND=127.0.0.1\n');(base/'old').mkdir();(base/'app').symlink_to(base/'old')
   payload=root/'payload'/'project';payload.mkdir(parents=True)
   for d in ('server','web','tables','client','draft-studio','deploy','analysis','tools'):(payload/d).mkdir()
   for f in ('requirements.txt','analysis/route-coverage.json','tools/public_proxy.py'):(payload/f).write_text('fixture')
   archive=root/'archive.tar.gz'
   with tarfile.open(archive,'w:gz')as t:t.add(payload,arcname='project')
   fake=root/'bin';fake.mkdir()
   health='exit 1' if fail else "while [ \"$1\" != \"-o\" ]; do shift; done; printf '%s' '{\"status\":\"ok\",\"combat\":{\"available\":true}}' > \"$2\""
   cmds={'sudo':'exec "$@"','systemctl':'exit 0','journalctl':'exit 0','sleep':'exit 0','curl':f'case "$*" in *codeload.github.com*) while [ "$1" != "-o" ]; do shift; done; cp "{archive}" "$2";; *) {health};; esac','python3':"""if [ "$1" = -m ]; then mkdir -p "$3/bin"; printf '#!/bin/sh\\nexit 0\\n' > "$3/bin/pip"; chmod +x "$3/bin/pip"; fi\nexit 0"""}
   for name,body in cmds.items():
    f=fake/name;f.write_text('#!/bin/sh\n'+body+'\n');f.chmod(0o755)
   source=Path('deploy/update-vps.sh').read_text().replace('base=/opt/db2',f'base={base}').replace('/var/lib/db2',str(data)).replace('/etc/db2/server.env',str(conf))
   script=root/'update.sh';script.write_text(source);env={**os.environ,'PATH':str(fake)+':'+os.environ['PATH']};result=subprocess.run(['bash',str(script)],env=env,capture_output=True,text=True,timeout=30)
   self.assertEqual(result.returncode!=0,fail,result.stderr)
   self.assertEqual((base/'app').resolve()==(base/'old').resolve(),fail)
   backups=list((base/'backups').glob('pre-update-*'));self.assertEqual(len(backups),1);self.assertEqual((backups[0]/'data'/'game.sqlite3').read_text(),'saved');self.assertEqual(conf.read_text(),'DB2_BIND=127.0.0.1\n')
 def test_success_and_rollback(self):
  for fail in (False,True):
   with self.subTest(fail=fail):self.run_update(fail)
