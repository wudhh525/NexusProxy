# PowerShell 7 + Windows, Node and Rust MSVC. Keep signing/ private, never publish it.
param([switch]$Init,[switch]$PackOnly,[string]$Notes='国内分流与代理恢复、流量采样、订阅维护、节点分页和更新校验改进。')
$ErrorActionPreference='Stop'
Push-Location -LiteralPath $PSScriptRoot
$ver=(Get-Content tauri.conf.json -Raw|ConvertFrom-Json).version
$keyfile=Join-Path $PSScriptRoot 'signing\updates.dpapi'
$pubfile=Join-Path $PSScriptRoot 'updates.pub'
$key=[System.Security.Cryptography.ECDsa]::Create([System.Security.Cryptography.ECCurve+NamedCurves]::nistP256)
try{
 if(Test-Path -LiteralPath $keyfile){
   $raw=[System.Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyfile),$null,'CurrentUser')
   $read=0
   $key.ImportPkcs8PrivateKey($raw,[ref]$read)
   [Array]::Clear($raw)
 }elseif($Init){
   if(Test-Path -LiteralPath $pubfile){ throw 'A public key already exists. Use the original signing profile or explicitly provision a separate release channel.' }
   New-Item -ItemType Directory -Force signing|Out-Null
   [IO.File]::WriteAllBytes($keyfile,[System.Security.Cryptography.ProtectedData]::Protect($key.ExportPkcs8PrivateKey(),$null,'CurrentUser'))
 }else{ throw 'No private release key available; use npm run win for a portable build.' }
 $point=$key.ExportParameters($false).Q
 [byte[]]$pub=@(4)+$point.X+$point.Y
 if($Init -and !(Test-Path -LiteralPath $pubfile)){[IO.File]::WriteAllBytes($pubfile,$pub)}
 if([Convert]::ToBase64String($pub) -ne [Convert]::ToBase64String([IO.File]::ReadAllBytes($pubfile))){throw 'Release key mismatch'}
 if($Init){return}
 if(!$PackOnly){
   npm.cmd --prefix .. run win
   if($LASTEXITCODE){throw 'Build failed'}
 }
 $exe=Join-Path $PSScriptRoot 'target\release\nexus-proxy.exe'
 if((Get-Item $exe).VersionInfo.ProductVersion -ne $ver){throw 'Product version mismatch'}
 $tools=Join-Path $PSScriptRoot 'target\nsis-tools'
 $zip=Join-Path $tools 'nsis.zip'
 $nsis=Join-Path $tools 'nsis-3.13\makensis.exe'
 New-Item -ItemType Directory -Path $tools -Force|Out-Null
 if(!(Test-Path $zip)){Invoke-WebRequest 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip' -OutFile $zip}
 if((Get-FileHash $zip).Hash -ne 'ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8'){throw 'NSIS checksum mismatch'}
 Expand-Archive -LiteralPath $zip -DestinationPath $tools -Force
 & $nsis /INPUTCHARSET UTF8 /V2 "/DVER=$ver" setup.nsi
 if($LASTEXITCODE){throw 'Installer failed'}
 $file=Get-Item "target\release\NexusProxy-$ver-Setup-x64.exe"
 $meta=[ordered]@{product='app.nexusproxy.win';platform='windows-x64';version=$ver;notes=$Notes;sha256=(Get-FileHash $file).Hash.ToLowerInvariant();bytes=$file.Length}
 $msg=[Text.Encoding]::UTF8.GetBytes(($meta|ConvertTo-Json -Compress))
 $sig=$key.SignData($msg,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)
 @{data=[Convert]::ToBase64String($msg);signature=[Convert]::ToBase64String($sig)}|ConvertTo-Json -Compress|Set-Content 'target\release\windows-x64.json' -Encoding utf8NoBOM
}finally{$key.Dispose();Pop-Location}
