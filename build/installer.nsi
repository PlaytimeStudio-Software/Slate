Unicode true
!include "MUI2.nsh"

!define PRODUCT "Slate"
!ifndef VERSION
  !define VERSION "1.4.1"
!endif
!ifndef EXE
  !define EXE "..\target\release\slate.exe"
!endif
!define COMPANY "Playtime Studio"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"

Name "${PRODUCT}"
OutFile "..\release\Slate Setup ${VERSION}.exe"
RequestExecutionLevel user
BrandingText "${PRODUCT} ${VERSION}  |  Playtime Studio  |  Proprietary and confidential"

!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "nsDialogs.nsh"
!insertmacro GetParameters
!insertmacro GetOptions
!insertmacro GetParent
!insertmacro GetFileName
!insertmacro un.GetParent
!insertmacro un.GetFileName

Var Mode
Var Elevated
Var MachineDir
Var UserDir
Var AllRadio
Var UserRadio
Var ExistingNote
Var OldDir

!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "installerHeader.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "installerSidebar.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "installerSidebar.bmp"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "Welcome to ${PRODUCT} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "${PRODUCT} is Playtime Studio's own screenwriting application for writing, planning, revising and preparing film and television scripts for production.$\r$\n$\r$\nThis software is proprietary and confidential. It is for Playtime Studio staff and people the studio has authorized. Do not copy it or pass this installer on.$\r$\n$\r$\nSetup will install ${PRODUCT} on this computer, or update the copy that is already here. Your scripts, notes and settings are kept.$\r$\n$\r$\nClick Next to continue."
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenElevated
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWhenElevated
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ClearShield
!insertmacro MUI_PAGE_LICENSE "license.txt"
Page custom ModeShow ModeLeave
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ClearShield
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Run ${PRODUCT}"
!define MUI_FINISHPAGE_RUN_FUNCTION StartSlate
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function IsAdmin
  UserInfo::GetAccountType
  Pop $0
  ${If} $0 == "Admin"
    StrCpy $0 1
  ${Else}
    StrCpy $0 0
  ${EndIf}
FunctionEnd

Function ApplyMode
  ${If} $Mode == "all"
    SetShellVarContext all
    StrCpy $INSTDIR "$PROGRAMFILES64\${COMPANY}\${PRODUCT}"
    StrCpy $OldDir ""
    ${If} $MachineDir == "$PROGRAMFILES64\${PRODUCT}"
      StrCpy $OldDir $MachineDir
    ${ElseIf} $MachineDir != ""
      StrCpy $INSTDIR $MachineDir
    ${EndIf}
  ${Else}
    SetShellVarContext current
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\${COMPANY}\${PRODUCT}"
    StrCpy $OldDir ""
    ${If} $UserDir == "$LOCALAPPDATA\Programs\${PRODUCT}"
      StrCpy $OldDir $UserDir
    ${ElseIf} $UserDir != ""
      StrCpy $INSTDIR $UserDir
    ${EndIf}
  ${EndIf}
FunctionEnd

Function .onInit
  SetRegView 64
  ReadRegStr $MachineDir HKLM "${UNINSTALL_KEY}" "InstallLocation"
  ReadRegStr $UserDir HKCU "${UNINSTALL_KEY}" "InstallLocation"
  StrCpy $Mode "all"
  ${If} $UserDir != ""
  ${AndIf} $MachineDir == ""
    StrCpy $Mode "user"
  ${EndIf}
  StrCpy $Elevated 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/allusers" $R1
  ${IfNot} ${Errors}
    StrCpy $Elevated 1
    StrCpy $Mode "all"
  ${EndIf}
  Call ApplyMode
FunctionEnd

Function SkipWhenElevated
  ${If} $Elevated == 1
    Abort
  ${EndIf}
FunctionEnd

Function SetShield
  Exch $1
  GetDlgItem $2 $HWNDPARENT 1
  SendMessage $2 ${BCM_SETSHIELD} 0 $1
  Pop $1
FunctionEnd

Function ClearShield
  Push 0
  Call SetShield
FunctionEnd

Function ModeChanged
  Pop $3
  ${NSD_GetState} $AllRadio $3
  StrCpy $4 ""
  ${If} $3 == ${BST_CHECKED}
    ${If} $MachineDir != ""
      StrCpy $4 "There is already a per-machine installation.($MachineDir)$\r$\nWill reinstall/upgrade."
    ${EndIf}
    Call IsAdmin
    ${If} $0 == 0
      Push 1
    ${Else}
      Push 0
    ${EndIf}
  ${Else}
    ${If} $UserDir != ""
      StrCpy $4 "There is already a per-user installation.($UserDir)$\r$\nWill reinstall/upgrade."
    ${EndIf}
    Push 0
  ${EndIf}
  Call SetShield
  ${NSD_SetText} $ExistingNote $4
FunctionEnd

Function ModeShow
  ${If} $Elevated == 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Choose Installation Options" "Who should this application be installed for?"
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 24u "Please select whether you wish to make this software available to all users or just yourself"
  Pop $0
  ${NSD_CreateRadioButton} 12u 38u 100% 12u "Anyone who uses this computer (all users)"
  Pop $AllRadio
  ${NSD_AddStyle} $AllRadio ${WS_GROUP}
  ${NSD_OnClick} $AllRadio ModeChanged
  UserInfo::GetName
  Pop $0
  ${NSD_CreateRadioButton} 12u 56u 100% 12u "Only for me ($0)"
  Pop $UserRadio
  ${NSD_OnClick} $UserRadio ModeChanged
  ${NSD_CreateLabel} 0 104u 100% 24u ""
  Pop $ExistingNote
  ${If} $Mode == "all"
    ${NSD_Check} $AllRadio
  ${Else}
    ${NSD_Check} $UserRadio
  ${EndIf}
  Push 0
  Call ModeChanged
  nsDialogs::Show
FunctionEnd

Function ModeLeave
  ${NSD_GetState} $AllRadio $3
  ${If} $3 == ${BST_CHECKED}
    StrCpy $Mode "all"
    Call IsAdmin
    ${If} $0 == 0
      System::Call 'shell32::ShellExecuteW(p $HWNDPARENT, w "runas", w "$EXEPATH", w "/allusers", w "", i 1) p .r5'
      ${If} $5 > 32
        Quit
      ${EndIf}
      Abort
    ${EndIf}
  ${Else}
    StrCpy $Mode "user"
  ${EndIf}
  Call ClearShield
  Call ApplyMode
FunctionEnd

; Started through Explorer so the program does not inherit the setup's administrator rights.
Function StartSlate
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\Slate.exe"'
FunctionEnd

Section "Install"
  SetRegView 64
  ${If} $Mode == "all"
  ${AndIf} $UserDir != ""
  ${AndIf} ${FileExists} "$UserDir\Uninstall.exe"
    ExecWait '"$UserDir\Uninstall.exe" /S _?=$UserDir'
    Delete "$UserDir\Uninstall.exe"
    RMDir "$UserDir"
  ${EndIf}
  SetOutPath "$INSTDIR"
  ; Copies from before 1.3.1 sit directly in Program Files; they move under the Playtime Studio folder.
  ; This runs after SetOutPath because the setup starts inside the old folder when Slate launches it, and Windows will not remove a folder a process is working in.
  ${If} $OldDir != ""
  ${AndIf} $OldDir != $INSTDIR
    Delete "$OldDir\Slate.exe"
    Delete "$OldDir\license.txt"
    Delete "$OldDir\icon.ico"
    Delete "$OldDir\Uninstall.exe"
    RMDir "$OldDir"
  ${EndIf}
  File "/oname=Slate.exe" "${EXE}"
  File "license.txt"
  SetOutPath "$INSTDIR\dictionaries"
  File "..\crates\slate-app\dictionaries\*.aff"
  File "..\crates\slate-app\dictionaries\*.dic"
  File "..\crates\slate-app\dictionaries\*-LICENSE.txt"
  SetOutPath "$INSTDIR"
  Delete "$INSTDIR\icon.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\Slate.exe" "" "$INSTDIR\Slate.exe" 0
  CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\Slate.exe" "" "$INSTDIR\Slate.exe" 0
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "Publisher" "Playtime Studio"
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Slate.exe,0"
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr SHCTX "${UNINSTALL_KEY}" "QuietUninstallString" "$\"$INSTDIR\Uninstall.exe$\" /S"
  WriteRegDWORD SHCTX "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD SHCTX "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegStr SHCTX "Software\Classes\.slate" "" "Slate.Script"
  WriteRegStr SHCTX "Software\Classes\Slate.Script" "" "Slate script"
  WriteRegStr SHCTX "Software\Classes\Slate.Script\DefaultIcon" "" "$INSTDIR\Slate.exe,0"
  WriteRegStr SHCTX "Software\Classes\Slate.Script\shell\open\command" "" '"$INSTDIR\Slate.exe" "%1"'
  WriteRegStr SHCTX "Software\Classes\.fdx\OpenWithProgids" "Slate.Script" ""
  WriteRegStr SHCTX "Software\Classes\.fountain\OpenWithProgids" "Slate.Script" ""
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; Windows keeps showing a cached picture for a shortcut it has seen before; this refreshes that cache.
  ${If} ${FileExists} "$SYSDIR\ie4uinit.exe"
    nsExec::Exec '"$SYSDIR\ie4uinit.exe" -show'
    Pop $0
  ${EndIf}
SectionEnd

Function un.onInit
  SetRegView 64
  ReadRegStr $MachineDir HKLM "${UNINSTALL_KEY}" "InstallLocation"
  ${If} $MachineDir == $INSTDIR
    SetShellVarContext all
    UserInfo::GetAccountType
    Pop $0
    ${If} $0 != "Admin"
      StrCpy $1 "_?=$INSTDIR"
      ${If} ${Silent}
        StrCpy $1 "/S $1"
      ${EndIf}
      System::Call 'shell32::ShellExecuteW(p 0, w "runas", w "$EXEPATH", w "$1", w "", i 1) p .r5'
      Quit
    ${EndIf}
  ${Else}
    SetShellVarContext current
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetRegView 64
  Delete "$INSTDIR\Slate.exe"
  Delete "$INSTDIR\license.txt"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR\dictionaries"
  RMDir "$INSTDIR"
  ${GetParent} "$INSTDIR" $0
  ${GetFileName} $0 $1
  ${If} $1 == "${COMPANY}"
    RMDir $0
  ${EndIf}
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  DeleteRegKey SHCTX "${UNINSTALL_KEY}"
  ReadRegStr $0 SHCTX "Software\Classes\.slate" ""
  ${If} $0 == "Slate.Script"
    DeleteRegKey SHCTX "Software\Classes\.slate"
  ${EndIf}
  DeleteRegKey SHCTX "Software\Classes\Slate.Script"
  DeleteRegValue SHCTX "Software\Classes\.fdx\OpenWithProgids" "Slate.Script"
  DeleteRegValue SHCTX "Software\Classes\.fountain\OpenWithProgids" "Slate.Script"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
