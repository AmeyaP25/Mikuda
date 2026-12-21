; Glimpse's installer for Windows, made with NSIS (zlib license).
; Build it with installer/build.ps1. Only for this user: no administrator.
; The voice files are not in it: Glimpse fetches them with one click.

Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !error "Use installer/build.ps1"
!endif

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mikuda"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define CHROME "Software\Google\Chrome\NativeMessagingHosts"

Name "Glimpse"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Mikuda"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "Glimpse ${VERSION} beta"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Glimpse"
VIAddVersionKey "FileDescription" "Glimpse installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "..\assets\mikuda.ico"
!define MUI_UNICON "..\assets\mikuda.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install Glimpse"
!define MUI_WELCOMEPAGE_TEXT "Glimpse is a voice assistant that floats on your desktop. This is a beta: some parts are not tested on many computers yet.$\r$\n$\r$\nTouch the mouse or keyboard and Glimpse pauses. Press Esc twice and it stops.$\r$\n$\r$\nIt is installed only for you and needs no administrator."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Open Glimpse"
!define MUI_FINISHPAGE_RUN_FUNCTION OpenGlimpse
!define MUI_FINISHPAGE_TEXT "Glimpse is in the Start menu.$\r$\n$\r$\nThe first setup helps you choose a brain and get the voice. The voice files are about 560 MB."

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Ask a running Glimpse to close, as `app --toggle` does, and wait for it.
!macro CloseGlimpse un
Function ${un}CloseGlimpse
  StrCpy $1 0
  ${Do}
    System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\MikudaApp") p .r0'
    ${If} $0 P= 0
      ${ExitDo}
    ${EndIf}
    ${If} $1 = 0
      System::Call 'kernel32::SetEvent(p r0)'
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r0)'
    IntOp $1 $1 + 1
    ${If} $1 > 60
      ${ExitDo}
    ${EndIf}
    Sleep 250
  ${Loop}
  ; Another assistant, or Chrome, may still use the program.
  ${DoWhile} ${FileExists} "$INSTDIR\mikuda.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\mikuda.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Glimpse is still in use. Quit it from its icon near the clock. Also close Claude Code, Codex and Chrome if they use it. Then press Retry." /SD IDCANCEL IDRETRY again
    Abort "Glimpse is still in use. Nothing was changed."
    again:
  ${Loop}
FunctionEnd
!macroend
!insertmacro CloseGlimpse ""
!insertmacro CloseGlimpse "un."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "Glimpse needs 64-bit Windows 10 or 11." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Function OpenGlimpse
  Exec '"$WINDIR\explorer.exe" "$SMPROGRAMS\Glimpse.lnk"'
FunctionEnd

Section "Glimpse"
  Call CloseGlimpse
  SetOutPath "$INSTDIR"
  File "..\target\release\mikuda.exe"
  File "..\target\release\WebView2Loader.dll"
  File "..\LICENSE"
  File "..\THIRD-PARTY-NOTICES.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; conhost --headless runs it with no terminal window.
  ${DisableX64FSRedirection}
  Delete "$SMPROGRAMS\Mikuda.lnk"
  CreateShortcut "$SMPROGRAMS\Glimpse.lnk" "$WINDIR\System32\conhost.exe" '--headless "$INSTDIR\mikuda.exe" app' "$INSTDIR\mikuda.exe" 0 SW_SHOWNORMAL "" "Glimpse, a voice assistant for your desktop"

  ; The voice needs Microsoft's Visual C++ files. Most computers have them.
  StrCpy $2 "yes"
  ${IfNot} ${FileExists} "$WINDIR\System32\msvcp140_1.dll"
  ${OrIfNot} ${FileExists} "$WINDIR\System32\vcruntime140_1.dll"
    StrCpy $2 "no"
  ${EndIf}
  ${EnableX64FSRedirection}

  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Glimpse"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\mikuda.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "Ferdous Mikdad"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0

  ${If} $2 == "no"
    MessageBox MB_YESNO|MB_ICONQUESTION "To hear and speak, Glimpse needs Microsoft's free Visual C++ files, and this PC does not have them. Open Microsoft's download now? You can also type to Glimpse without them." /SD IDNO IDNO skip
    ExecShell "open" "https://aka.ms/vs/17/release/vc_redist.x64.exe"
    skip:
  ${EndIf}
SectionEnd

Section "Uninstall"
  Call un.CloseGlimpse
  Delete "$INSTDIR\mikuda.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Glimpse.lnk"
  ; Starting with Windows, only if it starts this very program.
  ReadRegStr $0 HKCU "${RUN}" "Mikuda"
  ${If} $0 == 'conhost.exe --headless "$INSTDIR\mikuda.exe" app'
    DeleteRegValue HKCU "${RUN}" "Mikuda"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL}"

  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete Glimpse's voice files, settings, history, memory and keys on this PC? This cannot be undone. Press No if you may install Glimpse again." /SD IDNO IDNO keep
  RMDir /r "$LOCALAPPDATA\Mikuda"
  RMDir /r "$APPDATA\Mikuda"
  DeleteRegKey HKCU "${CHROME}\${HELPER}"
  nsExec::Exec 'cmdkey /delete:Mikuda/claude-api-key'
  nsExec::Exec 'cmdkey /delete:Mikuda/gemini-api-key'
  nsExec::Exec 'cmdkey /delete:Mikuda/sarvam-api-key'
  keep:
SectionEnd
