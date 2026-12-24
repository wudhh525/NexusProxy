"""Build the four fixed permissionless resource-package manifests used by PackageInstaller."""
from pathlib import Path
from subprocess import run
from zipfile import ZipFile,ZIP_DEFLATED
import shutil
assets=Path('bin/assets/cores')
assets.mkdir(parents=True,exist_ok=True)
with ZipFile('tools/android-15/lib/apksigner.jar') as lib,ZipFile('bin/apksig.jar','w',ZIP_DEFLATED) as jar:
    for item in lib.namelist():
        if item.startswith('com/android/apksig/') and item.endswith('.class'):
            jar.writestr(item,lib.read(item))
shutil.copyfile('tools/android-15/NOTICE.txt','bin/assets/AndroidTools-NOTICE.txt')
for slot in ('ma','mb','xa','xb'):
    name='Mihomo' if slot[0]=='m' else 'Xray'
    manifest=Path('bin/corepack/AndroidManifest.xml')
    manifest.parent.mkdir(exist_ok=True,parents=True)
    manifest.write_text(f"""<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="app.nexusproxy.mobile.core.{slot}" android:versionCode="1" android:versionName="1">
    <uses-sdk android:minSdkVersion="29" android:targetSdkVersion="35"/>
    <application android:label="NexusProxy · {name} 内核 {slot[1].upper()}" android:hasCode="false" android:allowBackup="false" android:extractNativeLibs="true"/>
</manifest>""",encoding='utf8')
    run(['tools/android-15/aapt2.exe','link','-I','tools/android-35/android.jar','--manifest',str(manifest),'-o','bin/pack-apk.zip'],check=True)
    with ZipFile('bin/pack-apk.zip') as z:
        (assets/(slot+'.bin')).write_bytes(z.read('AndroidManifest.xml'))
