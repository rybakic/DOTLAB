Unicode true
!include "LogicLib.nsh"

!ifndef REPOSITORY
  !error "Pass /DREPOSITORY=owner/repository"
!endif

Name "DOTLAB"
!ifndef SETUP_OUTPUT
  !define SETUP_OUTPUT "DOTLAB-Download-Setup.exe"
!endif
OutFile "${SETUP_OUTPUT}"
RequestExecutionLevel user
Icon "../frontend/public/rybaq-icon.ico"
ShowInstDetails show
Page instfiles

Section
  DetailPrint "Downloading the latest version of DOTLAB..."
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "install-latest.ps1"
  StrCpy $0 ""
  ${If} ${Silent}
    StrCpy $0 "-Silent"
  ${EndIf}
  ExecWait '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\install-latest.ps1" -Repository "${REPOSITORY}" $0' $1
  ${If} $1 != 0
    SetErrorLevel 1
    Abort
  ${EndIf}
SectionEnd
