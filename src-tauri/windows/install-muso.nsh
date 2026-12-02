!include WordFunc.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include Win\RestartManager.nsh

!ifndef DASHBO_MUSO_VERSION
  !include "${TAURIDIR}\target\muso-bundle\version.nsh"
!endif
!define /ifndef DASHBO_MUSO_PAYLOAD "${TAURIDIR}\target\muso-bundle\Muso-setup.exe"
!define /ifndef DASHBO_MUSO_REGKEY "Software\muso\Muso"

Var DashboMusoExe
Var DashboMusoVersion
Var DashboMusoSufficient
Var DashboMusoSetupCode
Var DashboMusoMessage

Function DashboCheckMuso
  StrCpy $DashboMusoSufficient 0
  StrCpy $DashboMusoExe ""
  ; Tauri's Muso installer stores the unquoted install directory here, including custom paths.
  ReadRegStr $0 HKCU "${DASHBO_MUSO_REGKEY}" ""
  ${If} $0 == ""
  ${OrIfNot} ${FileExists} "$0\muso.exe"
    ReadRegStr $0 HKLM "${DASHBO_MUSO_REGKEY}" ""
  ${EndIf}
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\muso.exe"
    StrCpy $DashboMusoExe "$0\muso.exe"
    ${GetFileVersion} "$DashboMusoExe" $DashboMusoVersion
    ${If} $DashboMusoVersion != ""
      ${VersionCompare} "$DashboMusoVersion" "${DASHBO_MUSO_VERSION}" $0
      ${If} $0 != "2"
        StrCpy $DashboMusoSufficient 1
      ${EndIf}
    ${EndIf}
  ${EndIf}
FunctionEnd

Function DashboInstallMuso
  Call DashboCheckMuso
  ${If} $DashboMusoSufficient = 1
    DetailPrint "Muso $DashboMusoVersion ist bereits installiert."
    Return
  ${EndIf}
  ; Muso's silent updater can close a running player. Let the user finish playback first.
  ${If} $DashboMusoExe != ""
    !insertmacro RestartManager_StartSession $R0
    ${If} $R0 != ""
      !insertmacro RestartManager_RegisterFile $R0 "$DashboMusoExe"
      ${If} $0 = 0
        System::Call 'rstrtmgr::RmGetList(i R0, *i .r1, *i .r2, p 0, *i .r3) i .r0'
      ${EndIf}
      !insertmacro RestartManager_EndSession $R0
      ${If} $0 = 234
        StrCpy $DashboMusoMessage "Bitte das laufende Muso schließen und das Dashbohub-Setup erneut starten."
        Goto muso_failed
      ${EndIf}
    ${EndIf}
  ${EndIf}
  InitPluginsDir
  DetailPrint "Installiere Muso ${DASHBO_MUSO_VERSION} ..."
  ClearErrors
  File "/oname=$PLUGINSDIR\Muso-setup.exe" "${DASHBO_MUSO_PAYLOAD}"
  IfErrors muso_launch_failed
  ExecWait '"$PLUGINSDIR\Muso-setup.exe" /S' $DashboMusoSetupCode
  IfErrors muso_launch_failed
  ${If} $DashboMusoSetupCode != 0
    StrCpy $DashboMusoMessage "Muso-Setup fehlgeschlagen (Code $DashboMusoSetupCode)."
    Goto muso_failed
  ${EndIf}
  Call DashboCheckMuso
  ${If} $DashboMusoSufficient != 1
    StrCpy $DashboMusoMessage "Muso-Setup hat keine kompatible Installation registriert."
    Goto muso_failed
  ${EndIf}
  Return
  muso_launch_failed:
    StrCpy $DashboMusoMessage "Das mitgelieferte Muso-Setup konnte nicht gestartet werden."
  muso_failed:
    DetailPrint "$DashboMusoMessage"
    MessageBox MB_OK|MB_ICONSTOP "$DashboMusoMessage" /SD IDOK
    SetErrorLevel 1
    Abort "$DashboMusoMessage"
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  Call DashboInstallMuso
!macroend
