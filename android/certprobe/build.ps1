# Windows Go 1.27.5, Android NDK r27d. Update build.ps1 checksums after rebuilding.
$ErrorActionPreference="Stop"
Set-Location -LiteralPath $PSScriptRoot
$ndk="$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin"
go mod verify
if($LASTEXITCODE){exit 1}
$env:GOOS="android";$env:CGO_ENABLED="1";$env:GOARM="7"
foreach($code in @('arm64:aarch64-linux-android','amd64:x86_64-linux-android','arm:armv7a-linux-androideabi','386:i686-linux-android')){
  $env:GOARCH,$target=$code.Split(':')
  $env:CC="$ndk\$($target)29-clang.cmd"
  go build -trimpath -ldflags '-s -w -extldflags=-Wl,-z,max-page-size=16384' -o "../tools/certprobe-$env:GOARCH.so" .
  if($LASTEXITCODE){exit 1}
  Get-FileHash "../tools/certprobe-$env:GOARCH.so"
}
