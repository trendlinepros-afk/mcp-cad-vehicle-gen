; What Tauri's own uninstaller leaves behind. Projects (in Documents) are
; the player's work and are never touched.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; Downloaded textures: a cache, fetched again if ever needed.
    RMDir /r "$LOCALAPPDATA\Vehicle Studio\texture-library"
    RMDir "$LOCALAPPDATA\Vehicle Studio"
    ; "Delete the application data" ticked: the saved Claude API key too.
    ${If} $DeleteAppDataCheckboxState = 1
      nsExec::Exec 'cmdkey.exe /delete:anthropic-api-key.vehicle-studio'
      Pop $0
    ${EndIf}
  ${EndIf}
!macroend
