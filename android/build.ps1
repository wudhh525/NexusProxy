# Windows, PowerShell, JDK 17+, Node 22.12+ and Python 3.
$ErrorActionPreference="Stop"
Set-Location -LiteralPath $PSScriptRoot
function CheckFile($path,$hash){
  if((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $hash){throw "SHA256 mismatch: $path"}
}
function AndroidTool($dir,$archive,$url,$hash){
  if(!(Test-Path $dir)){
    if(!(Test-Path $archive)){curl.exe -fSL --retry 2 $url -o $archive;if($LASTEXITCODE){throw $url}}
    CheckFile $archive $hash
    tar.exe -xf $archive -C tools
    if($LASTEXITCODE -or !(Test-Path $dir)){throw "Failed to extract: $archive"}
  }
}
AndroidTool tools/android-35 tools/sdk.zip https://dl.google.com/android/repository/platform-35_r02.zip 0988CACAD01B38A18A47BAC14A0695F246BC76C1B06C0EEB8EB0DC825AB0C8E0
AndroidTool tools/android-15 tools/build.zip https://dl.google.com/android/repository/build-tools_r35_windows.zip 5753C679A1B90BCF6FBC9945A2CE39DFB9E74F1DF0831A1E1866AE5B594326F0
# certprobe: Go 1.27.5 + NDK r27d, see certprobe/build.ps1
CheckFile tools/certprobe-386.so 192cf48a34b8310e3ee3c19c3ff7759ef7fc1d739cc14ec6e52f8c2e014b0c4a
CheckFile tools/certprobe-amd64.so 42662fcae72d43d35fc706022cc790f0800882898632340a2b41363c69de6e3a
CheckFile tools/certprobe-arm.so ee58351e2ae7c124f9373b653ad39c4e6d8bfd6630ac51687ee8437377d07179
CheckFile tools/certprobe-arm64.so 822000ff13faf5b2258e43b91475d51aa65f0f1b9fe87ff26b3bf6159f3f9520
CheckFile tools/mihomo-android-arm64-v8-v1.19.35.gz E4392F29E9F9858772570C5BAC5E5E21D64E8CD7794759C2FDFFAD17A3201824
CheckFile tools/Xray-android-arm64-v8a.zip EDCEFC25B9B3195B11E18624C8269A969D6AABC39C6298A9A5AB29DE15D46F3B
CheckFile tools/mihomo-android-386-v1.19.35.gz 3a6089a529437b072985191757904402d2993ade17fd1a3084b45cbf65ac61f7
CheckFile tools/mihomo-android-amd64-v1.19.35.gz b1ebbd021eef483d04395cd51178ac2e875f31aeabb6325fbcc9bed852f21692
CheckFile tools/mihomo-android-armv7-v1.19.35.gz d11dd4bca33ef7e4c1d09a990e2c03a3f0105300946c73bb7fc840c35d89e08f
CheckFile tools/Xray-android-amd64.zip 48c266cdb9660dade968814e2f91d84e6aff534b7c3762ca3e385fb8aa475bd8
CheckFile tools/hev-socks5-tunnel.aar 1BBDF035CF1185BCFF63A3C8396B4949CFF8CF385023D3F4D16DFF786902AD34
CheckFile tools/okhttp-3.14.9.jar 2570FAB55515CBF881D7A4CEEF49FC515490BC027057E666776A2832465AECA0
CheckFile tools/okio-1.17.2.jar F80CE42D2FFAC47AD4C47E1D6F980D604D247CEB1A886705CF4581AB0C9FE2B8
tar.exe -xf tools/hev-socks5-tunnel.aar -C tools classes.jar
if($LASTEXITCODE){exit 1}
if(!(Test-Path ../node_modules/.bin/vue-tsc.cmd)){npm.cmd ci --prefix ..; if($LASTEXITCODE){exit 1}}
New-Item -ItemType Directory -Force bin/assets/rules | Out-Null
python packaging.py;if($LASTEXITCODE){exit 1}
Copy-Item rules/* bin/assets/rules/ -Force
Copy-Item ../shared/routeSets.json bin/assets/ -Force
Copy-Item ui/aiSites.json bin/assets/ -Force
Copy-Item *-LICENSE.txt bin/assets/ -Force
& ../node_modules/.bin/vue-tsc.cmd --noEmit *> bin/types.log;if($LASTEXITCODE){gc bin/types.log -first 20;exit 1}; & ../node_modules/.bin/vite.cmd build *> bin/vite.log;$code=$LASTEXITCODE;gc bin/vite.log -tail 5; if($code){exit 1}
$ErrorActionPreference="Stop"
$bt='tools/android-15';$sdk='tools/android-35/android.jar'
New-Item -ItemType Directory -Force bin/gen,bin/classes,bin/dex,bin/assets/www|out-null
& "$bt/aapt2.exe" compile --dir res -o bin/resources.zip
if($LASTEXITCODE){exit 1}
& "$bt/aapt2.exe" link -I $sdk -o bin/base.apk --manifest AndroidManifest.xml --java bin/gen -A bin/assets bin/resources.zip
if($LASTEXITCODE){exit 1}
$files=(ls app/*.java,bin/gen/app/nexusproxy/mobile/*.java).FullName
javac -encoding UTF-8 -source 8 -target 8 -Xlint:-options -bootclasspath "$sdk;$bt/core-lambda-stubs.jar" -classpath 'tools/classes.jar;tools/okhttp-3.14.9.jar;tools/okio-1.17.2.jar;bin/apksig.jar' -d bin/classes $files
if($LASTEXITCODE){exit 1}
jar cf bin/main.jar -C bin/classes .
if($LASTEXITCODE){exit 1}
java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 29 --lib $sdk --output bin/dex bin/main.jar bin/apksig.jar tools/classes.jar tools/okhttp-3.14.9.jar tools/okio-1.17.2.jar
if($LASTEXITCODE){exit 1}
python bundle.py
if($LASTEXITCODE){exit 1}
& "$bt/zipalign.exe" -f -P 16 4 bin/unsigned.apk bin/aligned.apk
if($LASTEXITCODE){exit 1}
$apk='bin/NexusProxy-0.7.10-android-universal.apk'
New-Item -ItemType Directory -Force signing | Out-Null
try {
  if(!(Test-Path signing/pass.dpapi) -or !(Test-Path signing/release.p12)){throw 'Missing original release signing credentials. Refusing to create a different identity.'}
  $pass=ConvertTo-SecureString (Get-Content signing/pass.dpapi -Raw).Trim()
  $env:NEXUS_STOREPASS=[Net.NetworkCredential]::new('',$pass).Password
  foreach($arch in @('universal','arm64-v8a','armeabi-v7a','x86_64','x86')){
  if($arch -ne 'universal'){
    & "$bt/zipalign.exe" -f -P 16 4 "bin/unsigned-$arch.apk" bin/aligned.apk
    if($LASTEXITCODE){exit 1}
  }
  $apk="bin/NexusProxy-0.7.10-android-$arch.apk"
  java -jar "$bt/lib/apksigner.jar" sign --ks signing/release.p12 --ks-key-alias nexus --ks-pass env:NEXUS_STOREPASS --v4-signing-enabled false --out $apk bin/aligned.apk
  if($LASTEXITCODE){exit 1}
java -jar "$bt/lib/apksigner.jar" verify --verbose --print-certs $apk
if($LASTEXITCODE){exit 1}
& "$bt/zipalign.exe" -c -P 16 4 $apk
if($LASTEXITCODE){exit 1}
Get-FileHash $apk
  }
}finally{Remove-Item Env:NEXUS_STOREPASS -ErrorAction SilentlyContinue}
