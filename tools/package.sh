#!/bin/zsh
# 在 Mac 上一次做出所有安裝檔 → dist/。第一次先跑 tools/setup-mac.sh。
# 用法：package.sh [mac|win]（不給就全部）
set -e; setopt null_glob
cd "$(dirname "$0")/.."; ROOT=$PWD; T=$ROOT/.tools
export PATH=$T/bin:$T/venv/bin:$HOME/.cargo/bin:$PATH MACOSX_DEPLOYMENT_TARGET=11.0
# 不要把本機的使用者路徑留在公開的程式裡
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); N=GokuPet-$V
mkdir -p dist

mac() { # 目標 檔名
  cargo build --release --target $1
  local D=$(mktemp -d); local A="$D/悟空桌面寵物.app"; mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
  cp target/$1/release/goku-pet "$A/Contents/MacOS/"; cp assets/icon.icns "$A/Contents/Resources/"
  sed "s/@VERSION@/$V/" packaging/Info.plist > "$A/Contents/Info.plist"
  codesign --force --sign - "$A"; codesign --verify --strict "$A"     # 沒有簽章的 ARM 程式會直接被系統擋下
  ln -s /Applications "$D/Applications"
  rm -f dist/$N-$2.dmg
  hdiutil create -quiet -volname "悟空桌面寵物" -srcfolder "$D" -format ULMO -ov dist/$N-$2.dmg
  rm -rf "$D"
}

if [ "$1" != win ]; then
  mac x86_64-apple-darwin macOS-Intel
  mac aarch64-apple-darwin macOS-AppleSilicon
fi
if [ "$1" != mac ]; then
  tools/make_res.sh
  cargo zigbuild --release --target x86_64-pc-windows-gnu
  E=$ROOT/target/x86_64-pc-windows-gnu/release/goku-pet.exe
  # 設定視窗需要的小程式庫，要跟執行檔放在一起
  L=$(ls -t target/x86_64-pc-windows-gnu/release/build/webview2-com-sys*/out/x64/WebView2Loader.dll target/x86_64-pc-windows-gnu/release/build/webview2-com-sys/*/out/x64/WebView2Loader.dll 2>/dev/null | head -1)
  cp "$ROOT/$L" ${E:h}/WebView2Loader.dll
  NSISDIR=$T/nsis/share/nsis $T/nsis/bin/makensis -V2 -INPUTCHARSET UTF8 -DVERSION=$V -DEXE=$E -DDLL=${E:h}/WebView2Loader.dll -DOUT=$ROOT/dist/$N-Windows-x64-Setup.exe packaging/windows.nsi
  rm -f dist/$N-Windows-x64-Portable.zip; (cd ${E:h} && zip -q $ROOT/dist/$N-Windows-x64-Portable.zip goku-pet.exe WebView2Loader.dll)
fi
(cd dist && shasum -a 256 $N-* > SHA256SUMS.txt)
ls -lh dist
