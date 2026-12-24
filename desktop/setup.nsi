Unicode True
!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!include "WordFunc.nsh"
!ifndef VER
 !error "Missing /DVER"
!endif
!define APP "NexusProxy"
!define REG "Software\Microsoft\Windows\CurrentVersion\Uninstall\NexusProxy"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define MUI_ICON "icons\icon.ico"
!define MUI_UNICON "icons\icon.ico"
Name "NexusProxy · 星枢代理"
OutFile "target\release\NexusProxy-${VER}-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\NexusProxy"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
ManifestDPIAware true
VIProductVersion "${VER}.0"
VIAddVersionKey "ProductName" "NexusProxy"
VIAddVersionKey "FileDescription" "NexusProxy · 星枢代理 安装程序"
VIAddVersionKey "ProductVersion" "${VER}"
VIAddVersionKey "FileVersion" "${VER}"
VIAddVersionKey "LegalCopyright" "NexusProxy"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
Var portable
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "此版本需要 64 位 Windows。"
    Abort
  ${EndIf}
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/PORTABLE" $R1
  ${IfNot} ${Errors}
    StrCpy $portable 1
  ${Else}
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\NexusProxy"
    ReadRegStr $R1 HKCU "${REG}" "DisplayVersion"
    ${If} $R1 != ""
      ${VersionCompare} "$R1" "${VER}" $R2
      ${If} $R2 == 1
        MessageBox MB_ICONSTOP "已安装更高版本，未覆盖。" /SD IDOK
        Abort
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd
Section
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ClearErrors
  File /oname=NexusProxy.new.exe "target\release\nexus-proxy.exe"
  IfErrors failed
  IfFileExists "$INSTDIR\NexusProxy.exe" 0 replace
  ClearErrors
  Delete "$INSTDIR\NexusProxy.previous.exe"
  ClearErrors
  Rename "$INSTDIR\NexusProxy.exe" "$INSTDIR\NexusProxy.previous.exe"
  IfErrors failed
replace:
  ClearErrors
  Rename "$INSTDIR\NexusProxy.new.exe" "$INSTDIR\NexusProxy.exe"
  IfErrors rollback
  ${If} $portable != 1
    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    IfErrors rollback
    WriteRegStr HKCU "${REG}" "DisplayName" "NexusProxy · 星枢代理"
    WriteRegStr HKCU "${REG}" "DisplayVersion" "${VER}"
    WriteRegStr HKCU "${REG}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${REG}" "DisplayIcon" "$INSTDIR\NexusProxy.exe"
    WriteRegStr HKCU "${REG}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${REG}" "NoModify" 1
    WriteRegDWORD HKCU "${REG}" "NoRepair" 1
    CreateShortcut "$SMPROGRAMS\NexusProxy.lnk" "$INSTDIR\NexusProxy.exe"
  ${EndIf}
  Delete "$INSTDIR\NexusProxy.previous.exe"
  Goto done
rollback:
  Delete "$INSTDIR\NexusProxy.exe"
  Rename "$INSTDIR\NexusProxy.previous.exe" "$INSTDIR\NexusProxy.exe"
failed:
  Delete "$INSTDIR\NexusProxy.new.exe"
  MessageBox MB_ICONSTOP "安装未完成。请从托盘选择「恢复网络并退出」，检查空间和写入权限后重试。" /SD IDOK
  SetErrorLevel 1
  Abort
done:
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  ClearErrors
  Delete "$INSTDIR\NexusProxy.exe"
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "请先从系统托盘退出星枢代理，再卸载。" /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
  ReadRegStr $0 HKCU "${RUN}" "NexusProxy"
  ${If} $0 == '"$INSTDIR\NexusProxy.exe" --autostart'
    DeleteRegValue HKCU "${RUN}" "NexusProxy"
  ${EndIf}
  Delete "$SMPROGRAMS\NexusProxy.lnk"
  DeleteRegKey HKCU "${REG}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
