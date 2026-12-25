#!/bin/sh
# Builds everything and the installer from Linux. Needs: Rust, MinGW-w64, NSIS.
set -e
cd "$(dirname "$0")/.."; ROOT=$(pwd)
get() { sed -n "s/^$1 = \"\(.*\)\"/\1/p" brand.toml; }
T=x86_64-pc-windows-gnu
if rustup target list --installed 2>/dev/null | grep -q $T; then CARGO="cargo build --target $T"; else CARGO="scripts/xb build"; fi
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc-posix}
$CARGO --release -p ls-tap; $CARGO --release -p liquidshell
mkdir -p dist; ID=$(get id); V=$(get version)
cp target/$T/release/liquidshell.exe "dist/$ID.exe"
# The 64-bit installer stub ships with Linux builds of NSIS.
makensis -V2 -X"Target amd64-unicode" -DNAME="$(get name)" -DID="$ID" -DPUBLISHER="$(get publisher)" -DVERSION="$V" -DEXE="$ID.exe" -DROOT="$ROOT" -DBUILT="$ROOT/target/$T/release/liquidshell.exe" -DOUT="$ROOT/dist/$ID-Setup-$V.exe" installer/setup.nsi
(cd dist && sha256sum "$ID-Setup-$V.exe" > SHA256SUMS.txt); ls -l dist
