; Client data in %APPDATA%\Veilora is kept on purpose. Only the start-at-login entry goes.
!macro customUnInstall
  ${ifNot} ${isUpdated}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Veilora"
  ${endIf}
!macroend
