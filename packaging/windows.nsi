; 悟空桌面寵物 Windows 安裝檔。只裝給目前的使用者，不需要系統管理員權限。
; makensis -DVERSION=1.0.0 -DEXE=... -DOUT=... packaging/windows.nsi
Unicode true
!include "MUI2.nsh"
Name "悟空桌面寵物"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\GokuPet"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GokuPet"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1028 "ProductName" "Goku Desktop Pet"
VIAddVersionKey /LANG=1028 "FileDescription" "悟空桌面寵物 安裝程式"
VIAddVersionKey /LANG=1028 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1028 "LegalCopyright" ""
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\goku-pet.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "TradChinese"

!macro StopApp
  nsExec::Exec 'taskkill /F /IM goku-pet.exe'
  Pop $0
  Sleep 500
!macroend

Section
  !insertmacro StopApp
  SetOutPath "$INSTDIR"
  File "/oname=goku-pet.exe" "${EXE}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\悟空桌面寵物.lnk" "$INSTDIR\goku-pet.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "悟空桌面寵物"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\goku-pet.exe"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Timmy5818"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; 先拿掉 Claude Code 裡的通知，不然之後每次都會找不到程式
  ExecWait '"$INSTDIR\goku-pet.exe" --remove-hooks'
  !insertmacro StopApp
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "GokuPet"
  DeleteRegKey HKCU "${UNKEY}"
  Delete "$SMPROGRAMS\悟空桌面寵物.lnk"
  Delete "$INSTDIR\goku-pet.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$APPDATA\GokuPet\settings.json"
  Delete "$APPDATA\GokuPet\state"
  Delete "$APPDATA\GokuPet\lock"
  RMDir "$APPDATA\GokuPet"
SectionEnd
