; Wolf Basic Windows Installer (NSIS 3+)
; Copyright (c) 2026 IntelligentWolf Ltd, Oak House, Reeds Crescent, Watford WD24 4QP

Unicode true
SetOverwrite on
SetCompress auto
SetCompressor /solid lzma
RequestExecutionLevel admin
ManifestDPIAware true

!ifndef VERSION
  !error "VERSION must be defined"
!endif
!ifndef STAGE_DIR
  !error "STAGE_DIR must be defined"
!endif
!ifndef ICON_PATH
  !error "ICON_PATH must be defined"
!endif
!ifndef OUT_FILE
  !error "OUT_FILE must be defined"
!endif
!ifndef LICENSE_PATH
  !error "LICENSE_PATH must be defined"
!endif

!define APP_NAME "Wolf Basic"
!define STUDIO_NAME "Wolf Basic Studio"
!define PUBLISHER "IntelligentWolf Ltd"
!define WEBSITE_URL "https://wolfbasic.com/"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\WolfBasic"
!define APP_REG_KEY "Software\IntelligentWolf Ltd\Wolf Basic"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$PROGRAMFILES64\Wolf Basic"
InstallDirRegKey HKLM "${APP_REG_KEY}" "InstallDir"
BrandingText "IntelligentWolf Ltd"
ShowInstDetails show
ShowUnInstDetails show

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\wb-ide.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Wolf Basic Studio"
!define MUI_FINISHPAGE_LINK "Visit wolfbasic.com"
!define MUI_FINISHPAGE_LINK_LOCATION "${WEBSITE_URL}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_PATH}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Wolf Basic Studio & CLI (required)" SecCore
  SectionIn RO
  SetShellVarContext all
  SetOutPath "$INSTDIR"

  File /r "${STAGE_DIR}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Wolf Basic"
  CreateShortcut "$SMPROGRAMS\Wolf Basic\${STUDIO_NAME}.lnk" "$INSTDIR\wb-ide.exe" "" "$INSTDIR\wolfbasic.ico" 0
  CreateShortcut "$SMPROGRAMS\Wolf Basic\Wolf Basic Examples.lnk" "$INSTDIR\examples" "" "$INSTDIR\wolfbasic.ico" 0
  CreateShortcut "$SMPROGRAMS\Wolf Basic\Uninstall Wolf Basic.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\wolfbasic.ico" 0

  WriteRegStr HKLM "${APP_REG_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${APP_REG_KEY}" "Version" "${VERSION}"

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0

  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_NAME} ${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\wolfbasic.ico"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "URLInfoAbout" "${WEBSITE_URL}"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL_REG_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_REG_KEY}" "NoRepair" 1
  WriteRegDWORD HKLM "${UNINSTALL_REG_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Add Wolf Basic CLI to system PATH" SecPath
  System::Call 'Kernel32::SetEnvironmentVariable(t "WB_INST_DIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = $$env:WB_INST_DIR.TrimEnd([char]92); $$p = [Environment]::GetEnvironmentVariable('Path', 'Machine'); $$a = @(if ($$p) { $$p.Split(';') | Where-Object { $$_ -and $$_.TrimEnd([char]92) -ne $$d } }); [Environment]::SetEnvironmentVariable('Path', (($$a + $$d) -join ';'), 'Machine')"`
SectionEnd

Section "Create Desktop shortcut" SecDesktop
  SetShellVarContext all
  CreateShortcut "$DESKTOP\${STUDIO_NAME}.lnk" "$INSTDIR\wb-ide.exe" "" "$INSTDIR\wolfbasic.ico" 0
SectionEnd

Section "Associate .vbp project files" SecAssoc
  WriteRegStr HKCR ".vbp" "" "WolfBasic.Project"
  WriteRegStr HKCR "WolfBasic.Project" "" "Wolf Basic Project"
  WriteRegStr HKCR "WolfBasic.Project\DefaultIcon" "" "$INSTDIR\wolfbasic.ico,0"
  WriteRegStr HKCR "WolfBasic.Project\shell\open\command" "" '"$INSTDIR\wb-ide.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "Install Wolf Basic Studio (wb-ide.exe), CLI compiler (wb.exe), standalone stub (wb-stub.exe), and example projects."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPath} "Add the Wolf Basic install directory to the system PATH so wb and wolfbasic work from any terminal."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Create a Wolf Basic Studio shortcut on the Desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAssoc} "Open .vbp project files directly in Wolf Basic Studio."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext all

  System::Call 'Kernel32::SetEnvironmentVariable(t "WB_INST_DIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = $$env:WB_INST_DIR.TrimEnd([char]92); $$p = [Environment]::GetEnvironmentVariable('Path', 'Machine'); if ($$p) { $$a = @($$p.Split(';') | Where-Object { $$_ -and $$_.TrimEnd([char]92) -ne $$d }); [Environment]::SetEnvironmentVariable('Path', ($$a -join ';'), 'Machine') }"`

  ReadRegStr $0 HKCR ".vbp" ""
  ${If} $0 == "WolfBasic.Project"
    DeleteRegKey HKCR ".vbp"
  ${EndIf}
  DeleteRegKey HKCR "WolfBasic.Project"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'

  Delete "$DESKTOP\${STUDIO_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\Wolf Basic"
  RMDir /r "$INSTDIR"

  DeleteRegKey HKLM "${UNINSTALL_REG_KEY}"
  DeleteRegKey HKLM "${APP_REG_KEY}"
  DeleteRegKey /ifempty HKLM "Software\IntelligentWolf Ltd"
SectionEnd
