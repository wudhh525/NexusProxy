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
!define MUI_WELCOMEPAGE_TEXT "覆盖安装会保留节点、订阅、规则和已更新的内核。$\r$\n$\r$\n如正在使用星枢代理，请先从托盘选择「恢复网络并退出」，安装后再重新连接。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "将移除主程序、独立内核及更新安装包缓存。保留节点、订阅、规则和偏好设置。与便携版共用的内核会在下次启动时重新释放内置版本。请先从托盘退出程序。"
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
        SetErrorLevel 1
        Abort
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd
!macro BeginMaintenance
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\NexusProxy-Setup-CurrentUser") p.r0 ?e'
  Pop $1
  ${If} $0 == 0
  ${OrIf} $1 == 183
    MessageBox MB_ICONSTOP "另一个安装或卸载任务正在运行，请稍后再试。" /SD IDOK
    SetErrorLevel 1
    Abort
  ${EndIf}
  ; Renaming a running EXE can succeed on Windows and strand a running previous version.
check_main:
  IfFileExists "$INSTDIR\NexusProxy.exe" 0 ready
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\NexusProxy.exe", i 0x40000000, i 7, p 0, i 3, i 0, p 0) p.r0'
  IntCmp $0 -1 in_use
  System::Call 'kernel32::CloseHandle(p r0)'
  Goto ready
in_use:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "主程序正在运行或不可写。请从托盘选择「恢复网络并退出」，再点重试。仅关闭窗口可能仍在后台运行。" /SD IDCANCEL IDRETRY check_main
  SetErrorLevel 1
  Abort
ready:
!macroend
Section
  SetShellVarContext current
  !insertmacro BeginMaintenance
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ; Repair an interrupted swap before staging a new one.
  IfFileExists "$INSTDIR\NexusProxy.exe" stage
  IfFileExists "$INSTDIR\NexusProxy.previous.exe" 0 stage
  ClearErrors
  Rename "$INSTDIR\NexusProxy.previous.exe" "$INSTDIR\NexusProxy.exe"
  IfErrors failed
stage:
  ClearErrors
  Delete "$INSTDIR\NexusProxy.previous.exe"
  Delete "$INSTDIR\NexusProxy.new.exe"
  IfErrors failed
  File /oname=NexusProxy.new.exe "target\release\nexus-proxy.exe"
  IfErrors failed
  ${If} $portable != 1
    ClearErrors
    Delete "$INSTDIR\Uninstall.new.exe"
    IfErrors failed
    WriteUninstaller "$INSTDIR\Uninstall.new.exe"
    IfErrors failed
  ${EndIf}
  IfFileExists "$INSTDIR\NexusProxy.exe" 0 replace
  ClearErrors
  Rename "$INSTDIR\NexusProxy.exe" "$INSTDIR\NexusProxy.previous.exe"
  IfErrors failed
replace:
  ClearErrors
  Rename "$INSTDIR\NexusProxy.new.exe" "$INSTDIR\NexusProxy.exe"
  IfErrors restore_old
  ${If} $portable != 1
    System::Call 'kernel32::MoveFileExW(w "$INSTDIR\Uninstall.new.exe", w "$INSTDIR\Uninstall.exe", i 9) i.r0'
    StrCmp $0 0 rollback
    WriteRegStr HKCU "${REG}" "DisplayName" "NexusProxy · 星枢代理"
    WriteRegStr HKCU "${REG}" "DisplayVersion" "${VER}"
    WriteRegStr HKCU "${REG}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${REG}" "DisplayIcon" "$INSTDIR\NexusProxy.exe"
    WriteRegStr HKCU "${REG}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${REG}" "NoModify" 1
    WriteRegDWORD HKCU "${REG}" "NoRepair" 1
    CreateShortcut "$SMPROGRAMS\NexusProxy.lnk" "$INSTDIR\NexusProxy.exe"
  ${EndIf}
prune:
  ClearErrors
  Delete "$INSTDIR\NexusProxy.previous.exe"
  IfErrors 0 done
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "新版已安装，但旧程序仍被占用。请退出旧程序后重试，或稍后重新安装以清理。" /SD IDCANCEL IDRETRY prune
  SetErrorLevel 1
  Abort
rollback:
  Delete "$INSTDIR\NexusProxy.exe"
restore_old:
  IfFileExists "$INSTDIR\NexusProxy.previous.exe" 0 failed
  Rename "$INSTDIR\NexusProxy.previous.exe" "$INSTDIR\NexusProxy.exe"
failed:
  Delete "$INSTDIR\NexusProxy.new.exe"
  ${If} $portable != 1
    Delete "$INSTDIR\Uninstall.new.exe"
  ${EndIf}
  MessageBox MB_ICONSTOP "安装未完成。请从托盘选择「恢复网络并退出」，检查空间和写入权限后重试。" /SD IDOK
  SetErrorLevel 1
  Abort
done:
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  !insertmacro BeginMaintenance
  ReadRegStr $0 HKCU "${REG}" "InstallLocation"
  StrCmp $0 "$INSTDIR" 0 repair
  IfFileExists "$INSTDIR\NexusProxy.exe" 0 repair
  ${GetFileVersion} "$INSTDIR\NexusProxy.exe" $0
  StrCmp $0 "${VER}.0" 0 repair
  ClearErrors
  Delete "$INSTDIR\NexusProxy.previous.exe"
  Delete "$INSTDIR\NexusProxy.new.exe"
  Delete "$INSTDIR\Uninstall.new.exe"
  IfErrors busy
  ClearErrors
  ExecWait '"$INSTDIR\NexusProxy.exe" --uninstall-runtime' $0
  IfErrors busy
  StrCmp $0 3 restore
  StrCmp $0 0 0 busy
  ; ExecWait can return just before Windows releases the helper's image.
  ; Do not deregister the installation until the file is really gone.
  StrCpy $2 24
release_image:
  ClearErrors
  Delete "$INSTDIR\NexusProxy.exe"
  IfErrors image_busy
  IfFileExists "$INSTDIR\NexusProxy.exe" image_busy removed
image_busy:
  IntOp $2 $2 - 1
  IntCmp $2 0 busy busy
  Sleep 125
  Goto release_image
removed:
  ReadRegStr $0 HKCU "${RUN}" "NexusProxy"
  ${If} $0 == '"$INSTDIR\NexusProxy.exe" --autostart'
    DeleteRegValue HKCU "${RUN}" "NexusProxy"
  ${EndIf}
  Delete "$SMPROGRAMS\NexusProxy.lnk"
  DeleteRegKey HKCU "${REG}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Goto done
repair:
  MessageBox MB_ICONSTOP "安装位置或版本不一致。请先覆盖安装，再从 Windows 设置卸载。" /SD IDOK
  Goto failed
restore:
  MessageBox MB_ICONSTOP "有待恢复的系统代理设置。请打开星枢代理，再从托盘选择「恢复网络并退出」后卸载。" /SD IDOK
  Goto failed
busy:
  MessageBox MB_ICONSTOP "主程序、内核或更新缓存被占用或不可写。请退出所有星枢代理（包括便携版），检查权限后重试。" /SD IDOK
failed:
  SetErrorLevel 1
  Abort
done:
SectionEnd
