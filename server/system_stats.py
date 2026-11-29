"""Low-overhead Linux host and DB2 process metrics for the authenticated admin."""
import os,shutil,time
from pathlib import Path

_last_cpu=None

def _cpu():
 global _last_cpu
 try:
  fields=Path('/proc/stat').read_text().splitlines()[0].split()[1:]
  values=[int(v)for v in fields];idle=values[3]+(values[4]if len(values)>4 else 0);total=sum(values)
  previous=_last_cpu;_last_cpu=(total,idle)
  if previous is None:return None
  elapsed=total-previous[0]
  return round(max(0,min(100,100*(elapsed-(idle-previous[1]))/elapsed)),1)if elapsed>0 else 0.0
 except (OSError,ValueError,IndexError):return None

def _memory():
 try:
  rows={line.split(':',1)[0]:int(line.split()[1])*1024 for line in Path('/proc/meminfo').read_text().splitlines()if':'in line}
  total=rows['MemTotal'];available=rows.get('MemAvailable',rows.get('MemFree',0));used=max(0,total-available)
  return {'totalBytes':total,'usedBytes':used,'availableBytes':available,'percent':round(used*100/total,1)if total else 0}
 except (OSError,ValueError,KeyError,IndexError):return None

def _process_memory():
 try:
  for line in Path('/proc/self/status').read_text().splitlines():
   if line.startswith('VmRSS:'):return int(line.split()[1])*1024
 except (OSError,ValueError,IndexError):pass
 return None

def snapshot(database_path):
 path=Path(database_path).resolve();root=path.parent
 try:
  usage=shutil.disk_usage(root);disk={'totalBytes':usage.total,'usedBytes':usage.used,'freeBytes':usage.free,'percent':round(usage.used*100/usage.total,1)if usage.total else 0}
 except OSError:disk=None
 db_size=0
 for suffix in ('','-wal','-shm'):
  try:db_size+=(Path(str(path)+suffix).stat().st_size)
  except OSError:pass
 try:load=[round(v,2)for v in os.getloadavg()]
 except (AttributeError,OSError):load=None
 try:uptime=float(Path('/proc/uptime').read_text().split()[0])
 except (OSError,ValueError,IndexError):uptime=None
 return {'sampledAt':time.time(),'cpuPercent':_cpu(),'cores':os.cpu_count(),'loadAverage':load,'memory':_memory(),'processRssBytes':_process_memory(),'disk':disk,'databaseBytes':db_size,'hostUptimeSeconds':int(uptime)if uptime is not None else None}
