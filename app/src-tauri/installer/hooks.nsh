Var BeaconKeepSetup
Var BeaconUnhookResult

!macro BeaconDefaultInstallDir
  ${If} $INSTDIR == "$LOCALAPPDATA\Beacon"
    StrCpy $INSTDIR "$LOCALAPPDATA\Beacon\app"
  ${EndIf}
!macroend

!define MUI_CUSTOMFUNCTION_GUIINIT BeaconGuiInit
Function BeaconGuiInit
  !insertmacro BeaconDefaultInstallDir
FunctionEnd

!macro BeaconStop
  ${If} ${FileExists} "$INSTDIR\beacon.exe"
    nsExec::Exec '"$INSTDIR\beacon.exe" stop'
    Pop $0
  ${EndIf}
  nsExec::Exec 'taskkill /F /IM beacon-app.exe'
  Pop $0
  Sleep 1000
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro BeaconDefaultInstallDir
  SetOutPath $INSTDIR
  !insertmacro BeaconStop
!macroend

!macro BeaconRefreshProvider Provider Label
  ${If} ${FileExists} "$LOCALAPPDATA\Beacon\bin\${Provider}\beacon-hook.exe"
    nsExec::Exec '"$INSTDIR\beacon.exe" install --provider ${Provider} --yes'
    Pop $0
    ${If} $0 <> 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "The ${Label} integration could not be refreshed. Open Session integrations in Beacon to repair it." /SD IDOK
    ${EndIf}
  ${EndIf}
!macroend

!macro BeaconUnhookProvider Provider
  nsExec::Exec '"$INSTDIR\beacon.exe" uninstall --provider ${Provider} --yes'
  Pop $0
  ${If} $0 <> 0
    StrCpy $BeaconUnhookResult $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  StrCpy $1 6
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
    MessageBox MB_YESNO|MB_ICONQUESTION "Connect Beacon to Claude Code now? This adds Beacon's hooks to your Claude Code settings (a backup is kept)." IDYES +2
    StrCpy $1 7
  ${EndIf}
  ${If} $1 = 6
    nsExec::Exec '"$INSTDIR\beacon.exe" install --yes'
    Pop $0
    ${If} $0 <> 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "Beacon could not be connected to Claude Code. Run 'beacon install' from a terminal, or use Install in Beacon's settings, to try again." /SD IDOK
    ${EndIf}
  ${EndIf}
  !insertmacro BeaconRefreshProvider codex "Codex"
  !insertmacro BeaconRefreshProvider antigravity "Antigravity"
  !insertmacro BeaconRefreshProvider copilot "GitHub Copilot"
  Exec '"$INSTDIR\beacon-app.exe" --background'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  StrCpy $BeaconKeepSetup 0
  ${If} $UpdateMode = 1
  ${OrIf} $EXEDIR == $INSTDIR
    StrCpy $BeaconKeepSetup 1
  ${EndIf}
  ${If} $BeaconKeepSetup = 0
    StrCpy $BeaconUnhookResult missing
    ${If} ${FileExists} "$INSTDIR\beacon.exe"
      nsExec::Exec '"$INSTDIR\beacon.exe" uninstall --yes'
      Pop $BeaconUnhookResult
      !insertmacro BeaconUnhookProvider codex
      !insertmacro BeaconUnhookProvider antigravity
      !insertmacro BeaconUnhookProvider copilot
    ${EndIf}
    ${If} $BeaconUnhookResult != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "Some Beacon hooks could not be removed. Beacon's data, hook helpers and settings backups will be kept. Reinstall Beacon and remove the hooks from Session integrations, or remove the Beacon entries from the affected app's hook settings." /SD IDOK
    ${EndIf}
  ${EndIf}
  !insertmacro BeaconStop
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $BeaconKeepSetup = 0
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Beacon"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
    Delete "$LOCALAPPDATA\Beacon\autostart"
    ${If} $BeaconUnhookResult == 0
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete Beacon's data (settings, state, logs and hook backups) in $LOCALAPPDATA\Beacon, and the panel's browser data in $LOCALAPPDATA\${BUNDLEID}?" /SD IDNO IDNO +3
      RMDir /r "$LOCALAPPDATA\Beacon"
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${EndIf}
  ${EndIf}
!macroend
