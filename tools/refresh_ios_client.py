"""Refresh the in-game UI/auto overlay in an unsigned IPA without rebuilding native code."""
import argparse,copy,gzip,hashlib,json,shutil,tempfile,zipfile
from pathlib import Path
from tools.build_client import encrypt,file_hash
from tools.client_refresh import refresh
from tools.decode_jsc import decrypt,gunzip

def sha256(data):return hashlib.sha256(data).hexdigest()

def build(source,output):
    source=Path(source).expanduser().resolve();output=Path(output).expanduser().resolve()
    if not source.is_file():raise ValueError('Unsigned source IPA not found.')
    if source==output:raise ValueError('Source and output must be different files.')
    if output.exists():raise ValueError('Output already exists; choose a new filename.')
    output.parent.mkdir(parents=True,exist_ok=True)
    temporary=output.with_suffix(output.suffix+'.building')
    if temporary.exists():raise ValueError('Temporary build path already exists.')
    try:
        with zipfile.ZipFile(source)as zin:
            matches=[entry for entry in zin.infolist()if entry.filename.startswith('Payload/')and entry.filename.endswith('/assets/main/index.jsc')]
            if len(matches)!=1:raise ValueError('Expected exactly one iOS game JSC bundle.')
            bundle=matches[0];original=gunzip(decrypt(zin.read(bundle))).decode('utf-8')
            updated=refresh(original)
            encoded=encrypt(gzip.compress(updated.encode('utf-8'),mtime=0))
            with zipfile.ZipFile(temporary,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6)as zout:
                zout.comment=zin.comment
                for entry in zin.infolist():
                    info=copy.copy(entry)
                    if info.is_dir():
                        zout.writestr(info,b'');continue
                    if entry.filename==bundle.filename:
                        zout.writestr(info,encoded);continue
                    with zin.open(entry,'r')as src,zout.open(info,'w')as dst:shutil.copyfileobj(src,dst,1024*1024)
        with zipfile.ZipFile(temporary)as zout:
            entries=zout.namelist()
            if len(entries)!=len(set(entries)):raise ValueError('IPA contains duplicate archive paths.')
            refreshed=gunzip(decrypt(zout.read(bundle.filename))).decode('utf-8')
            if refreshed!=updated:raise ValueError('Updated JSC did not read back exactly.')
            if 'window.DB2PrivateBox' not in refreshed or 'Client response error' not in refreshed:raise ValueError('Updated chest/diagnostic controls are missing.')
        finish=temporary.stat().st_size
        digest=file_hash(temporary)
        report={'stage':'unsigned-private-ios-client-refresh-not-device-tested','source':str(source),'source_sha256':file_hash(source),'ipa':str(output),'ipa_sha256':digest,'ipa_bytes':finish,'bundle_path':bundle.filename,'bundle_sha256':sha256(encoded),'bundle_decoded_sha256':sha256(updated.encode('utf-8')),'native_code_rebuilt':False,'requires_resigning':True,'device_validation':'pending'}
        temporary.replace(output)
        output.with_suffix('.json').write_text(json.dumps(report,indent=2)+'\n')
        output.with_suffix('.patched.js').write_text(updated)
        print(json.dumps(report,indent=2));return report
    except BaseException:
        temporary.unlink(missing_ok=True)
        raise

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('source',type=Path);parser.add_argument('output',type=Path);args=parser.parse_args()
    try:build(args.source,args.output)
    except (OSError,ValueError,zipfile.BadZipFile)as error:raise SystemExit(str(error))
