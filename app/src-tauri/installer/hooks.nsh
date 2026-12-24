Var BeaconKeepSetup
Var BeaconUnhookResult
Var BeaconSharedWithLattice
Var BeaconAgents
Var BeaconAgentsFailed

!define LATTICE_UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C2B1B0E-5B0C-4C38-9C0B-2F1D7B9E6A41}_is1"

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

!macro BeaconEachAgent Do
  !insertmacro ${Do} claude "Claude Code" "" CLAUDE_CONFIG_DIR ".claude\*.*"
  !insertmacro ${Do} codex "Codex" "codex\" CODEX_HOME ".codex\*.*"
  !insertmacro ${Do} antigravity "Antigravity" "antigravity\" "" ".gemini\antigravity*"
  !insertmacro ${Do} copilot "GitHub Copilot" "copilot\" COPILOT_HOME ".copilot\*.*"
!macroend

!macro BeaconIfNew Helper Variable Folder
  StrCpy $0 ""
  !if "${Variable}" != ""
    ReadEnvStr $0 "${Variable}"
  !endif
  ${If} $0 == ""
    StrCpy $0 "$PROFILE\${Folder}"
  ${Else}
    StrCpy $0 "$0\*.*"
  ${EndIf}
  ${If} ${FileExists} "$0"
  ${AndIfNot} ${FileExists} "$LOCALAPPDATA\Beacon\bin\${Helper}beacon-hook.exe"
!macroend

!macro BeaconNameAgent Provider Label Helper Variable Folder
  !insertmacro BeaconIfNew "${Helper}" "${Variable}" "${Folder}"
    StrCpy $BeaconAgents "$BeaconAgents$\n    ${Label}"
  ${EndIf}
!macroend

!macro BeaconConnectAgent Provider Label Helper Variable Folder
  !insertmacro BeaconIfNew "${Helper}" "${Variable}" "${Folder}"
    nsExec::Exec '"$INSTDIR\beacon.exe" install --provider ${Provider} --yes'
    Pop $0
    ${If} $0 <> 0
      StrCpy $BeaconAgentsFailed "$BeaconAgentsFailed$\n    ${Label}"
    ${EndIf}
  ${EndIf}
!macroend

!macro BeaconFindLattice
  StrCpy $BeaconSharedWithLattice 0
  ReadRegStr $0 HKCU "${LATTICE_UNINSTALL_KEY}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0lattice.exe"
    StrCpy $BeaconSharedWithLattice 1
  ${EndIf}
!macroend

!macro BeaconForgetAutostart
  ClearErrors
  FileOpen $0 "$LOCALAPPDATA\Beacon\autostart" r
  ${IfNot} ${Errors}
    FileRead $0 $1
    FileClose $0
    StrCpy $1 $1 "" -14
    ${If} $1 == "beacon-app.exe"
      Delete "$LOCALAPPDATA\Beacon\autostart"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${BUNDLEID}"
  Delete "$LOCALAPPDATA\Beacon\icon.png"
  nsExec::Exec '"$INSTDIR\beacon.exe" install --connected --yes'
  Pop $0
  ${If} $0 <> 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Beacon could not refresh its hooks for every connected agent. Open Session integrations in Beacon's settings to repair them." /SD IDOK
  ${EndIf}
  StrCpy $BeaconAgents ""
  StrCpy $BeaconAgentsFailed ""
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
    !insertmacro BeaconEachAgent BeaconNameAgent
  ${EndIf}
  ${If} $BeaconAgents != ""
    MessageBox MB_YESNO|MB_ICONQUESTION "Beacon found these coding agents on this PC:$\n$BeaconAgents$\n$\nConnect Beacon to them now? This adds Beacon's hooks to their settings and keeps a backup. You can change this later under Session integrations in Beacon's settings." IDNO beacon_agents_done
    !insertmacro BeaconEachAgent BeaconConnectAgent
    ${If} $BeaconAgentsFailed != ""
      MessageBox MB_OK|MB_ICONEXCLAMATION "Beacon could not be connected to:$\n$BeaconAgentsFailed$\n$\nOpen Session integrations in Beacon's settings to try again."
    ${EndIf}
    beacon_agents_done:
  ${EndIf}
  Exec '"$INSTDIR\beacon-app.exe" --background'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  StrCpy $BeaconKeepSetup 0
  ${If} $UpdateMode = 1
  ${OrIf} $EXEDIR == $INSTDIR
    StrCpy $BeaconKeepSetup 1
  ${EndIf}
  !insertmacro BeaconFindLattice
  ${If} $BeaconKeepSetup = 0
  ${AndIf} $BeaconSharedWithLattice = 0
    StrCpy $BeaconUnhookResult missing
    ${If} ${FileExists} "$INSTDIR\beacon.exe"
      nsExec::Exec '"$INSTDIR\beacon.exe" uninstall --all --yes'
      Pop $BeaconUnhookResult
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
    !insertmacro BeaconForgetAutostart
    ${If} $BeaconSharedWithLattice = 1
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Lattice uses the same agent hooks and the data in $LOCALAPPDATA\Beacon, so both stay. You can disconnect agents in Lattice's settings.$\n$\nAlso delete the Beacon panel's browser data in $LOCALAPPDATA\${BUNDLEID}?" /SD IDNO IDNO +2
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${ElseIf} $BeaconUnhookResult == 0
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete Beacon's data (settings, state, logs and hook backups) in $LOCALAPPDATA\Beacon, and the panel's browser data in $LOCALAPPDATA\${BUNDLEID}?" /SD IDNO IDNO +3
      RMDir /r "$LOCALAPPDATA\Beacon"
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${EndIf}
  ${EndIf}
!macroend
