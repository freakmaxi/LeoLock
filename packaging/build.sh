#!/bin/sh
set -eu
target=aarch64-unknown-linux-musl
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
name=LeoLock-Diagnostic
launcher=packaging/mux_launch.sh
if [ "${1:-}" = trial ]; then
    name=LeoLock-Trial2
    launcher=packaging/trial/mux_launch.sh
    sh packaging/trial/build.sh
    LEOLOCK_ROM_CRC=$(python3 -c 'import zlib;print("%08X"%zlib.crc32(open("dist/LeoLockTrial2.gba","rb").read()))')
    export LEOLOCK_ROM_CRC
fi
cargo build --release --locked --offline --target "$target"
stage=$(mktemp -d)
mkdir -p "$stage/$name" dist
install -m 755 "target/$target/release/leolock" "$stage/$name/leolock"
install -m 755 "$launcher" "$stage/$name/mux_launch.sh"
install -m 644 LICENSE "$stage/$name/LICENSE"
(cd "$stage" && zip -X -q package.zip "$name"/* && unzip -t package.zip)
mv "$stage/package.zip" "dist/$name.muxapp"
shasum -a 256 "dist/$name.muxapp"
