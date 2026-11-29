; Flash Video installer (NSIS). Per-user: installs to %LOCALAPPDATA%\Flash Video, no administrator rights needed.
;
; Build it with installer\build.ps1 (it passes /DVERSION=... /DEXE=... and builds the program first).
;
; What it does
;   - copies flash-video.exe (the program is one file) and the icon, makes Start Menu and Desktop-free shortcuts
;   - at the end runs "flash-video.exe --install-ffmpeg": does nothing if this PC already has FFmpeg, otherwise
;     downloads it (checksum checked) into an "ffmpeg" folder inside the install folder. If that fails (no internet)
;     the installation still finishes and the app offers the download when it starts.
;   - registers the uninstaller with the real size (Settings > Apps)
;   - uninstalling removes the files the installer put there AND what the app made later: "ffmpeg" (downloaded) and
;     "data" (AI files, cut-outs, crash-recovery file). Installing over an older version keeps both.

Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!ifndef EXE
  !define EXE "..\target\release\flash-video.exe"
!endif
!ifndef OUT
  !define OUT "Flash Video Setup ${VERSION}.exe"
!endif

!define APP "Flash Video"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FlashVideo"

Name "${APP}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\${APP}"
InstallDirRegKey HKCU "Software\FlashVideo" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\flash-video.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP}"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

Section "Install"
  ; The size shown on the folder page: the program is small, FFmpeg is not.
  AddSize 216000
  SetOutPath "$INSTDIR"
  ; Updating while the program runs would fail on the .exe; say so instead of leaving a half installation.
  File "/oname=flash-video.exe" "${EXE}"
  File "/oname=icon.ico" "..\assets\icon.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\flash-video.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\FlashVideo" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "Flash Video"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1

  DetailPrint "Checking for FFmpeg..."
  nsExec::ExecToLog '"$INSTDIR\flash-video.exe" --install-ffmpeg'
  Pop $0
  ${If} $0 != 0
    DetailPrint "FFmpeg could not be downloaded now. ${APP} will offer to download it when it starts."
  ${EndIf}

  ; The size Windows lists for the app was measured before FFmpeg arrived: measure again.
  ${GetSize} "$INSTDIR" "/M=*.* /S=0K /G=1" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  ; what the app made later, as well as what was installed
  RMDir /r "$INSTDIR\ffmpeg"
  RMDir /r "$INSTDIR\data"
  Delete "$INSTDIR\flash-video.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\FlashVideo"
SectionEnd
