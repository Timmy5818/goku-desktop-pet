#!/bin/zsh
# 準備打包工具，全部放在專案的 .tools/（不會動到系統）：
#   Zig（編 Windows 版）、cargo-zigbuild、NSIS（做 Windows 安裝檔）、Pillow/fonttools（做素材）
set -e
cd "$(dirname "$0")/.."; T=$PWD/.tools; mkdir -p $T
export PATH=$HOME/.cargo/bin:$PATH
rustup target add x86_64-apple-darwin aarch64-apple-darwin x86_64-pc-windows-gnu
[ -d $T/venv ] || python3 -m venv $T/venv
$T/venv/bin/pip install -q ziglang==0.15.1 scons pillow fonttools
[ -x $T/bin/cargo-zigbuild ] || cargo install --locked --root $T cargo-zigbuild
if [ ! -x $T/nsis/bin/makensis ]; then
  V=3.11; U=https://downloads.sourceforge.net/project/nsis/NSIS%203/$V
  curl -fsSL -o $T/nsis.zip $U/nsis-$V.zip; curl -fsSL -o $T/nsis-src.tar.bz2 $U/nsis-$V-src.tar.bz2
  (cd $T && tar xjf nsis-src.tar.bz2 && unzip -qo nsis.zip)
  (cd $T/nsis-$V-src && $T/venv/bin/scons -s SKIPSTUBS=all SKIPPLUGINS=all SKIPUTILS=all SKIPMISC=all \
     NSIS_CONFIG_CONST_DATA_PATH=no VERSION=$V PREFIX=$T/nsis PREFIX_BIN=$T/nsis/bin install-compiler)
  mkdir -p $T/nsis/share; rm -rf $T/nsis/share/nsis; mv $T/nsis-$V $T/nsis/share/nsis
  rm -rf $T/nsis-$V-src $T/nsis.zip $T/nsis-src.tar.bz2
fi
NSISDIR=$T/nsis/share/nsis $T/nsis/bin/makensis -VERSION; echo
$T/venv/bin/python -m ziglang version
echo "✅ 工具準備好了"
