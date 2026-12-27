Target amd64-unicode
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!ifndef APP_EXE
  !error "Define APP_EXE with the path to the built MobSync.exe."
!endif
!ifndef OUTPUT
  !define OUTPUT "MobSync-windows-x64-setup.exe"
!endif

Name "MobSync ${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\MobSync\Programs"
Icon "mobsync.ico"
UninstallIcon "mobsync.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "MobSync"
VIAddVersionKey "FileDescription" "MobSync Windows Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MobSync contributors"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

!macro CheckInstance
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\MobSync.Desktop.01") p.r0 ?e'
  Pop $1
  ${If} $0 == 0
  ${OrIf} $1 == 183
    IfSilent +2
    MessageBox MB_ICONEXCLAMATION "Exit MobSync from the system tray first, then retry."
    SetErrorLevel 2
    Abort
  ${EndIf}
!macroend

!include LogicLib.nsh

Function .onInit
  !insertmacro CheckInstance
  StrCpy $INSTDIR "$LOCALAPPDATA\MobSync\Programs"
FunctionEnd

Function un.onInit
  !insertmacro CheckInstance
FunctionEnd

Section "MobSync"
  SetOutPath "$INSTDIR"
  ClearErrors
  File /oname=MobSync.new "${APP_EXE}"
  IfErrors failed
  ; Same-volume replacement is atomic. A failed commit leaves the old executable intact.
  System::Call 'kernel32::MoveFileExW(w "$INSTDIR\MobSync.new", w "$INSTDIR\MobSync.exe", i 9) i.r2'
  StrCmp $2 0 failed
  CreateShortcut "$SMPROGRAMS\MobSync.lnk" "$INSTDIR\MobSync.exe"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "DisplayName" "MobSync"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "DisplayIcon" "$INSTDIR\MobSync.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "NoRepair" 1
  SetErrorLevel 0
  Goto finished
failed:
  Delete "$INSTDIR\MobSync.new"
  IfSilent +2
  MessageBox MB_ICONSTOP "MobSync could not be installed. If you are updating, the existing executable was preserved."
  SetErrorLevel 1
  Abort
finished:
SectionEnd

Section "Uninstall"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MobSync"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync"
  Delete "$SMPROGRAMS\MobSync.lnk"
  Delete "$INSTDIR\MobSync.new"
  Delete "$INSTDIR\MobSync.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
