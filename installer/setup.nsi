; Per-user installer: no administrator rights, no services, no background updater.
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!ifndef NAME
  !error "Build through scripts/package.sh or scripts/package.ps1"
!endif
Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${ID}"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${NAME} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${PUBLISHER}"
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\${ID}"
!define MUI_ICON "${ROOT}\app\res\app.ico"
!define MUI_UNICON "${ROOT}\app\res\app.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "This installs ${NAME} just for you. It doesn't need administrator rights.$\r$\n$\r$\nNothing on your desktop changes until you turn it on inside the app."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--settings"
!define MUI_FINISHPAGE_RUN_TEXT "Open ${NAME}"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${NAME} needs 64-bit Windows 11." /SD IDOK
    Abort
  ${EndIf}
  SetOutPath "$INSTDIR"
  ; Ask a running copy to put Windows back and close before replacing it.
  IfFileExists "$INSTDIR\${EXE}" 0 +2
    nsExec::Exec '"$INSTDIR\${EXE}" --exit'
  ; Wait up to 20 seconds for it to let go of its file.
  StrCpy $2 0
  waiting:
    IfFileExists "$INSTDIR\${EXE}" 0 free
    ClearErrors
    FileOpen $1 "$INSTDIR\${EXE}" a
    IfErrors 0 opened
    IntOp $2 $2 + 1
    IntCmp $2 80 free
    Sleep 250
    Goto waiting
  opened:
    FileClose $1
  free:
  File "/oname=${EXE}" "${BUILT}"
  File "/oname=README.txt" "${ROOT}\docs\INSTALL.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}" "--settings"
  WriteRegStr HKCU "${UN}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UN}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegStr HKCU "${UN}" "InstallLocation" "$INSTDIR"
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
  ; An update started from inside the app asks to be reopened.
  ${GetParameters} $0
  ${GetOptions} $0 "/RUN" $1
  IfErrors +2
    Exec '"$INSTDIR\${EXE}" --tray'
SectionEnd

Section "Uninstall"
  ; Closes the app, restores Windows' look and settings, removes autostart and stored sign-ins.
  nsExec::Exec '"$INSTDIR\${EXE}" --uninstall'
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${UN}"
  RMDir /r "$LOCALAPPDATA\${ID}\module"
  RMDir /r "$LOCALAPPDATA\${ID}\cache"
  ; Explorer can keep the inactive module file open until you sign out; clear it at the next sign-in.
  IfFileExists "$LOCALAPPDATA\${ID}\module\*.*" 0 +2
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "${ID} cleanup" 'cmd.exe /d /c rd /s /q "$LOCALAPPDATA\${ID}\module"'
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete your ${NAME} settings, profiles and notes?" /SD IDNO IDNO keep
    RMDir /r "$LOCALAPPDATA\${ID}"
  keep:
SectionEnd
