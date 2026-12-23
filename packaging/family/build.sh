#!/bin/sh
set -eu
mkdir -p target/family/lib
: "${MUOS_SDL2:?Set MUOS_SDL2 to the full path of the ARM64 SDL2 shared library}"
test -f "$MUOS_SDL2"
ln -sf "$MUOS_SDL2" target/family/lib/libSDL2.so
. packaging/family/env.sh
sh packaging/trial/build.sh family
LEOLOCK_FAMILY_CRC=$(python3 -c 'import zlib;print("%08X"%zlib.crc32(open("dist/LeoLockFamily.gba","rb").read()))')
export LEOLOCK_FAMILY_CRC
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
cargo build --locked --offline --release --target aarch64-unknown-linux-musl
cargo build --locked --offline --release --features panel --target aarch64-unknown-linux-gnu
stage=$(mktemp -d)
mkdir "$stage/LeoLock"
install -m 755 target/aarch64-unknown-linux-musl/release/leolock "$stage/LeoLock/leolock"
install -m 755 target/aarch64-unknown-linux-gnu/release/leolock "$stage/LeoLock/panel"
install -m 755 packaging/family/mux_launch.sh packaging/family/show.sh "$stage/LeoLock/"
install -m 644 LICENSE assets/OFL.txt "$stage/LeoLock/"
python3 packaging/licenses.py >"$stage/LeoLock/THIRD-PARTY.txt"
for kind in glyph grid; do
    mkdir "$stage/LeoLock/$kind"
    install -m 644 "assets/$kind.png" "$stage/LeoLock/$kind/leolock.png"
done
install -m 644 assets/grid.png "$stage/LeoLock/grid/leolock_focused.png"
export LC_ALL=C TZ=UTC
for name in leolock panel; do
    if LC_ALL=C grep -aqF -e "$HOME" "$stage/LeoLock/$name"; then
        echo "$name contains a local path" >&2
        exit 1
    fi
done
touch -t 202601010000 "$stage"/LeoLock/* "$stage"/LeoLock/*/*.png
(cd "$stage" && zip -X -q package.zip LeoLock/* LeoLock/*/*.png && unzip -t package.zip)
mv "$stage/package.zip" dist/LeoLock.muxapp
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
cp dist/LeoLock.muxapp "dist/LeoLock-$version.muxapp"
shasum -a 256 dist/LeoLock.muxapp dist/LeoLockFamily.gba
