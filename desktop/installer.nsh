; Version 0.1 was a different program in a different folder; it makes room, its data stays where it is.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$LOCALAPPDATA\Programs\Veilora\Uninstall Veilora.exe" 0 +2
    ExecWait '"$LOCALAPPDATA\Programs\Veilora\Uninstall Veilora.exe" /S'
!macroend

; With Veilora already here, opening the installer is one step: it goes over the old version in the same
; folder and opens Veilora again. Shortcuts and the start-at-login entry stay as they are.
; Going back to an older version still asks. This hook is only the place where a function can be added.
!macro NSIS_HOOK_PREFINISHPAGE
  Var OneStep
  !define MUI_CUSTOMFUNCTION_GUIINIT OneStepUpdate
  Function OneStepUpdate
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "UninstallString"
    ReadRegStr $1 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 == ""
    ${OrIf} $1 == ""
    ${OrIf} $PassiveMode = 1
      Return
    ${EndIf}
    nsis_tauri_utils::SemverCompare "${VERSION}" $1
    Pop $2
    ${If} $2 <> -1
      StrCpy $OneStep 1
      StrCpy $PassiveMode 1
      StrCpy $UpdateMode 1
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OneStep = 1
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
!macroend

; The page that confirms uninstalling, without Tauri's "Delete app data": it would only clear a folder
; that Veilora does not use, and looks as if it deleted the clients.
!macroundef MUI_UNPAGE_CONFIRM
!macro MUI_UNPAGE_CONFIRM
  !undef MUI_PAGE_CUSTOMFUNCTION_SHOW
  !undef MUI_PAGE_CUSTOMFUNCTION_LEAVE
  !define MUI_UNCONFIRMPAGE_TEXT_TOP "$(keepsData)"
  !insertmacro MUI_UNPAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_CONFIRM
!macroend

; Texts can only be added after the languages, and this unused macro is what comes right behind them.
!macroundef MUI_RESERVEFILE_LANGDLL
!macro MUI_RESERVEFILE_LANGDLL
  LangString keepsData ${LANG_SIMPCHINESE} "将从这台电脑卸载 Veilora。客户、订单、照片和备份都会保留，重新安装后可以继续使用。"
  LangString keepsData ${LANG_ENGLISH} "Veilora will be removed from this computer. Clients, orders, photos and backups are kept and are there again after a new installation."
!macroend

; Client data in %APPDATA%\Veilora is kept on purpose. Only the start-at-login entry goes,
; and the note that it was set up, so that a new installation starts with the computer again.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Veilora"
    Delete "$APPDATA\Veilora\asked-autostart"
  ${EndIf}
!macroend
