#!/bin/zsh
# 依 Cargo.toml 的版本產生 assets/windows.res（圖示＋版本資訊＋manifest）
set -e
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); N=${V//./,},0
cat > assets/app.rc <<RC
// UTF-8
#pragma code_page(65001)
1 ICON "icon.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION $N
PRODUCTVERSION $N
BEGIN
  BLOCK "StringFileInfo" BEGIN
    BLOCK "040404B0" BEGIN
      VALUE "FileDescription", "悟空桌面寵物"
      VALUE "ProductName", "Goku Desktop Pet"
      VALUE "FileVersion", "$V"
      VALUE "ProductVersion", "$V"
      VALUE "OriginalFilename", "goku-pet.exe"
    END
  END
  BLOCK "VarFileInfo" BEGIN
    VALUE "Translation", 0x0404, 1200
  END
END
RC
(cd assets && ../.tools/venv/bin/python -m ziglang rc /:no-preprocess app.rc windows.res)
rm assets/app.rc; ls -la assets/windows.res
