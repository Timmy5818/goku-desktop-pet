#!/bin/zsh
# 做出 Mac 的兩個 pkg 安裝檔 → dist/（要有 Xcode 與 Flutter）。
# pkg 的「自訂」可以勾選要裝「AI 聊天視窗」「桌面寵物」；之後再執行一次就能改選。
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
  pkg "$A" $2 $3
  rm -rf "$D"
}


# pkg：App 本體一定裝；兩個元件各是一個沒有檔案、只放記號的小 pkg。
# 記號放在 /Library/Application Support/Kintoun/components（不能放進 App 裡，會破壞簽章）
pkg() { # App 晶片 檔名
  local R=$(mktemp -d) C="/Library/Application Support/Kintoun/components"
  mkdir -p $R/root $R/s-app $R/s-chat $R/s-pet
  ditto "$1" "$R/root/筋斗雲.app"
  pkgbuild --analyze --root $R/root $R/comp.plist >/dev/null
  plutil -replace 0.BundleIsRelocatable -bool NO $R/comp.plist
  printf '#!/bin/sh\npkill -x kintoun 2>/dev/null; pkill -x KintounSettings 2>/dev/null; exit 0\n' > $R/s-app/preinstall
  printf '#!/bin/sh\nrm -rf "%s"; mkdir -p "%s"; exit 0\n' "$C" "$C" > $R/s-app/postinstall
  for c in chat pet; do printf '#!/bin/sh\nmkdir -p "%s"; touch "%s/%s"; exit 0\n' "$C" "$C" $c > $R/s-$c/postinstall; done
  chmod +x $R/s-*/*
  pkgbuild --quiet --root $R/root --component-plist $R/comp.plist --install-location /Applications \
    --scripts $R/s-app --identifier io.github.timmy5818.kintoun --version $V $R/app.pkg
  for c in chat pet; do
    pkgbuild --quiet --nopayload --scripts $R/s-$c --identifier io.github.timmy5818.kintoun.$c --version $V $R/$c.pkg
  done
  cat > $R/dist.xml <<XML
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>筋斗雲 $V</title>
  <options customize="always" require-scripts="false" hostArchitectures="$2"/>
  <domains enable_localSystem="true"/>
  <choices-outline>
    <line choice="app"/>
    <line choice="chat"/>
    <line choice="pet"/>
  </choices-outline>
  <choice id="app" visible="false" title="筋斗雲"><pkg-ref id="io.github.timmy5818.kintoun"/></choice>
  <choice id="chat" title="AI 聊天視窗" description="和 Claude Code、Antigravity、SSH 遠端等 AI 聊天的視窗。"><pkg-ref id="io.github.timmy5818.kintoun.chat"/></choice>
  <choice id="pet" title="桌面寵物" description="待在桌面上、跟著 AI 狀態動的角色。"><pkg-ref id="io.github.timmy5818.kintoun.pet"/></choice>
  <pkg-ref id="io.github.timmy5818.kintoun" version="$V" onConclusion="none">app.pkg</pkg-ref>
  <pkg-ref id="io.github.timmy5818.kintoun.chat" version="$V">chat.pkg</pkg-ref>
  <pkg-ref id="io.github.timmy5818.kintoun.pet" version="$V">pet.pkg</pkg-ref>
</installer-gui-script>
XML
  rm -f dist/$N-$3.pkg
  productbuild --quiet --distribution $R/dist.xml --package-path $R dist/$N-$3.pkg
  rm -rf $R
}

ui_mac
mac x86_64-apple-darwin x86_64 macOS-Intel
mac aarch64-apple-darwin arm64 macOS-AppleSilicon
ls -lh dist
