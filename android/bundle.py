import gzip,sys
import zipfile
from pathlib import Path

targets = {'arm64-v8a':('arm64-v8','arm64-v8a',183),'x86_64':('amd64','amd64',62),
           'armeabi-v7a':('armv7',None,40),'x86':('386',None,3)}
def addlib(abi,kind,b,machine):
    if b[0:4] != bytes.fromhex('7f454c46') or int.from_bytes(b[18:20],'little')!=machine:
        raise ValueError(abi+': wrong binary '+kind)
    apk.writestr('lib/'+abi+'/lib'+kind+'.so',b)

with zipfile.ZipFile('bin/unsigned.apk', 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as apk:
    with zipfile.ZipFile('bin/base.apk') as base:
        for entry in base.infolist():
            apk.writestr(entry.filename, base.read(entry), compress_type=zipfile.ZIP_DEFLATED if entry.filename.startswith('assets/') else entry.compress_type)
    for dex in Path('bin/dex').glob('classes*.dex'):
        apk.write(dex, dex.name)
    with zipfile.ZipFile('tools/hev-socks5-tunnel.aar') as tunnel:
        for abi,(m,x,machine) in targets.items():
            probe={'arm64-v8a':'arm64','armeabi-v7a':'arm','x86':'386','x86_64':'amd64'}[abi]
            addlib(abi,'certprobe',Path('tools/certprobe-'+probe+'.so').read_bytes(),machine)
            with gzip.open('tools/mihomo-android-'+m+'-v1.19.35.gz','rb') as data:
                addlib(abi,'mihomo',data.read(),machine)
            if x:
                with zipfile.ZipFile('tools/Xray-android-'+x+'.zip') as archive:
                    addlib(abi,'xray',archive.read('xray'),machine)
            addlib(abi,'hev-socks5-tunnel',tunnel.read('jni/'+abi+'/libhev-socks5-tunnel.so'),machine)
with zipfile.ZipFile('bin/unsigned.apk') as unsigned:
    bad = unsigned.testzip()
    if bad:
        raise ValueError('Bad APK entry: '+bad)

# Preserve every feature for the selected CPU; the universal package remains available.
for cpu in targets:
    with zipfile.ZipFile('bin/unsigned.apk') as full,zipfile.ZipFile('bin/unsigned-'+cpu+'.apk','w',zipfile.ZIP_DEFLATED,compresslevel=9) as out:
        for e in full.infolist():
            if not e.filename.startswith('lib/') or e.filename.startswith('lib/'+cpu+'/'):
                out.writestr(e.filename,full.read(e.filename),compress_type=e.compress_type)
