Unicode true
!include "LogicLib.nsh"
!include "MUI2.nsh"

!ifndef REPOSITORY
  !error "Pass /DREPOSITORY=owner/repository"
!endif

Name "DOTLAB"
!ifndef SETUP_OUTPUT
  !define SETUP_OUTPUT "DOTLAB-Download-Setup.exe"
!endif
OutFile "${SETUP_OUTPUT}"
RequestExecutionLevel user
!define MUI_ICON "../frontend/public/rybaq-icon.ico"
ShowInstDetails nevershow
AutoCloseWindow true
!define MUI_PAGE_HEADER_TEXT "$(DownloadTitle)"
!define MUI_PAGE_HEADER_SUBTEXT "$(DownloadSubtitle)"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"

LangString DownloadTitle ${LANG_ENGLISH} "Preparing DOTLAB"
LangString DownloadSubtitle ${LANG_ENGLISH} "Downloading the latest version. The DOTLAB setup wizard will open next."
LangString DownloadTitle ${LANG_RUSSIAN} "Подготовка DOTLAB"
LangString DownloadSubtitle ${LANG_RUSSIAN} "Загружается последняя версия. Затем откроется мастер установки."

Section
  SetDetailsPrint none
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "install-latest.ps1"
  StrCpy $0 ""
  ${If} ${Silent}
    StrCpy $0 "-Silent"
  ${EndIf}
  nsExec::Exec '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\install-latest.ps1" -Repository "${REPOSITORY}" $0'
  Pop $1
  StrCmp $1 "0" done
  SetErrorLevel 1
  Abort
done:
SectionEnd
