; 悟空桌面寵物 Windows 安裝檔。只裝給目前的使用者，不需要系統管理員權限。
; makensis -DVERSION=1.2.0 -DEXE=... -DUI=<Flutter 的 Release 資料夾> -DOUT=... packaging/windows.nsi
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
VIAddVersionKey /LANG=1033 "ProductName" "Goku Desktop Pet"
VIAddVersionKey /LANG=1033 "FileDescription" "悟空桌面寵物 安裝程式"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" ""
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\goku-pet.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; 第一個是預設語言；系統是繁中或日文時會自動換
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "TradChinese"
!insertmacro MUI_LANGUAGE "Japanese"
LangString KEEP ${LANG_ENGLISH} "Also delete your settings and imported characters?$\nChoose No to keep them for a future install."
LangString KEEP ${LANG_TRADCHINESE} "要一起刪除設定和匯入的人物嗎？$\n選「否」的話，以後重新安裝可以繼續使用。"
LangString KEEP ${LANG_JAPANESE} "設定と読み込んだキャラクターも削除しますか？$\n「いいえ」を選ぶと、次にインストールしたときも使えます。"

!macro StopApp
  nsExec::Exec 'taskkill /F /IM goku-pet.exe'
  Pop $0
  nsExec::Exec 'taskkill /F /IM goku_settings.exe'
  Pop $0
  Sleep 500
!macroend

Section
  !insertmacro StopApp
  SetOutPath "$INSTDIR"
  File "/oname=goku-pet.exe" "${EXE}"
  ; 舊版的設定視窗元件，已經不用了
  Delete "$INSTDIR\WebView2Loader.dll"
  RMDir /r "$APPDATA\GokuPet\webview"
  ; 設定視窗（Flutter）放在 settings 資料夾；先清掉舊的，避免留下用不到的檔案
  RMDir /r "$INSTDIR\settings"
  SetOutPath "$INSTDIR\settings"
  File /r "${UI}\*.*"
  SetOutPath "$INSTDIR"
  File "/oname=LICENSES.txt" "..\docs\THIRD_PARTY.md"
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
  RMDir /r "$INSTDIR\settings"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ; 匯入的人物和設定要不要留，讓使用者決定；靜音解除安裝時留著
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(KEEP)" /SD IDNO IDNO keep
    RMDir /r "$APPDATA\GokuPet"
  keep:
SectionEnd
