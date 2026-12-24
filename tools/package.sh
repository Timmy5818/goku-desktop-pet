#!/bin/zsh
# 做出 Mac 的兩個 dmg → dist/（要有 Xcode 與 Flutter）。
# 正式發布一律用雲端打包（.github/workflows/build.yml），Windows 版也在那裡做。
set -e; setopt null_glob
cd "$(dirname "$0")/.."; ROOT=$PWD; T=$ROOT/.tools
export PATH=$T/flutter/bin:$T/bin:$T/venv/bin:$HOME/.cargo/bin:$PATH MACOSX_DEPLOYMENT_TARGET=11.0
# 不要把本機的使用者路徑留在公開的程式裡
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); N=Kintoun-$V
mkdir -p dist

# 設定畫面（Flutter）只做一次，兩種晶片都在裡面；裝進 dmg 前再拆成單一晶片，檔案比較小
ui_mac() {
  (cd app && flutter build macos --release --build-name=$V)
  UI=$ROOT/app/build/macos/Build/Products/Release/KintounSettings.app
}

mac() { # 目標 晶片 檔名
  cargo build --release --target $1
  local D=$(mktemp -d); local A="$D/筋斗雲.app"; mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
  cp target/$1/release/kintoun "$A/Contents/MacOS/"; cp assets/icon.icns "$A/Contents/Resources/"
  sed "s/@VERSION@/$V/" packaging/Info.plist > "$A/Contents/Info.plist"
  # Finder 的名稱跟著系統語言走：繁中與日文顯示「筋斗雲」，其他顯示 Kintoun
  for L in packaging/*.lproj; do cp -R "$L" "$A/Contents/Resources/"; done
  ditto "$UI" "$A/Contents/Resources/KintounSettings.app"
  # 只留這台 Mac 用得到的晶片
  find "$A/Contents/Resources/KintounSettings.app" -type f | while read f; do
    if lipo -info "$f" 2>/dev/null | grep -q "Architectures in the fat file"; then lipo -thin $2 "$f" -output "$f.thin" && mv "$f.thin" "$f"; fi
  done
  # 先簽裡面的，再簽外面的；沒有簽章的 ARM 程式會直接被系統擋下
  codesign --force --deep --sign - "$A/Contents/Resources/KintounSettings.app"
  codesign --force --sign - "$A"; codesign --verify --strict --deep "$A"
  ln -s /Applications "$D/Applications"
  rm -f dist/$N-$3.dmg
  hdiutil create -quiet -volname "筋斗雲" -srcfolder "$D" -format ULMO -ov dist/$N-$3.dmg
  rm -rf "$D"
}


ui_mac
mac x86_64-apple-darwin x86_64 macOS-Intel
mac aarch64-apple-darwin arm64 macOS-AppleSilicon
ls -lh dist
