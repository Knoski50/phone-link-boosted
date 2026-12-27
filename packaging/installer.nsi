Target amd64-unicode
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.2"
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
!include "MUI2.nsh"
!include "LogicLib.nsh"
!define MUI_ICON "mobsync.ico"
!define MUI_UNICON "mobsync.ico"
!define MUI_ABORTWARNING
!define MUI_CUSTOMFUNCTION_GUIINIT ConfigureWindow
!define MUI_BGCOLOR "F5F7FA"
!define MUI_DIRECTORYPAGE_TEXT_TOP "Choose where to install MobSync. Your preferences and device identity are stored separately."
!define MUI_FINISHPAGE_TITLE "MobSync is ready"
!define MUI_FINISHPAGE_TEXT "Open MobSync from the Windows Start menu."
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_INSTFILESPAGE_FINISHHEADER_TEXT "Installation complete"
!define MUI_INSTFILESPAGE_FINISHHEADER_SUBTEXT "MobSync was installed successfully."

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "MobSync"
VIAddVersionKey "FileDescription" "MobSync Windows Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MobSync contributors"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipExistingDirectory
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var ExistingInstall

Function ConfigureWindow
  ; Let Windows round the wizard's outer corners where DWM supports it.
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 33, *i 2, i 4) i.r8'
FunctionEnd

Function SkipExistingDirectory
  ${If} $ExistingInstall == 1
    Abort
  ${EndIf}
FunctionEnd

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

Function .onInit
  !insertmacro CheckInstance
  ReadRegStr $3 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "InstallLocation"
  StrCpy $ExistingInstall 0
  ${If} $3 != ""
    StrCpy $INSTDIR $3
    StrCpy $ExistingInstall 1
  ${ElseIf} ${FileExists} "$LOCALAPPDATA\MobSync\Programs\MobSync.exe"
    StrCpy $INSTDIR "$LOCALAPPDATA\MobSync\Programs"
    StrCpy $ExistingInstall 1
  ${Else}
    ; The v0.1.1 update helper expects the default directory even if repair is needed.
    IfSilent 0 +2
    StrCpy $INSTDIR "$LOCALAPPDATA\MobSync\Programs"
  ${EndIf}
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
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MobSync" "InstallLocation" "$INSTDIR"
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
