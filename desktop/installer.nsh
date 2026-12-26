; Version 0.1 was a different program in a different folder; it makes room, its data stays where it is.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$LOCALAPPDATA\Programs\Veilora\Uninstall Veilora.exe" 0 +2
    ExecWait '"$LOCALAPPDATA\Programs\Veilora\Uninstall Veilora.exe" /S'
!macroend

; Client data in %APPDATA%\Veilora is kept on purpose. Only the start-at-login entry goes.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Veilora"
  ${EndIf}
!macroend
