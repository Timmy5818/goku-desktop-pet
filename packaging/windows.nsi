; 筋斗雲 Windows 安裝檔。只裝給目前的使用者，不需要系統管理員權限。
; makensis -DVERSION=1.0.0 -DEXE=... -DOUT=... packaging/windows.nsi
Unicode true
!include "MUI2.nsh"
Name "筋斗雲"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Kintoun"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kintoun"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1028 "ProductName" "Kintoun"
VIAddVersionKey /LANG=1028 "FileDescription" "筋斗雲 安裝程式"
VIAddVersionKey /LANG=1028 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1028 "LegalCopyright" ""
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\kintoun.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "TradChinese"

!macro StopApp
  nsExec::Exec 'taskkill /F /IM kintoun.exe'
  Pop $0
  Sleep 500
!macroend

Section
  !insertmacro StopApp
  SetOutPath "$INSTDIR"
  File "/oname=kintoun.exe" "${EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\筋斗雲.lnk" "$INSTDIR\kintoun.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "筋斗雲"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\kintoun.exe"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Timmy5818"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; 先拿掉 Claude Code 裡的通知，不然之後每次都會找不到程式
  ExecWait '"$INSTDIR\kintoun.exe" --remove-hooks'
  !insertmacro StopApp
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Kintoun"
  DeleteRegKey HKCU "${UNKEY}"
  Delete "$SMPROGRAMS\筋斗雲.lnk"
  Delete "$INSTDIR\kintoun.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$APPDATA\Kintoun\settings.json"
  Delete "$APPDATA\Kintoun\state"
  Delete "$APPDATA\Kintoun\lock"
  RMDir "$APPDATA\Kintoun"
SectionEnd
