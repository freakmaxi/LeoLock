#!/bin/sh
set -eu
target=aarch64-unknown-linux-musl
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
sh packaging/trial/build.sh native
LEOLOCK_NATIVE_CRC=$(python3 -c 'import zlib; print("%08X"%zlib.crc32(open("dist/LeoLockNative.gba","rb").read()))')
export LEOLOCK_NATIVE_CRC
cargo build --release --locked --offline --target "$target"
stage=$(mktemp -d)
for name in LeoLock-Enable LeoLock-Remove; do
    mkdir "$stage/$name"
    install -m 755 packaging/native/mux_launch.sh "$stage/$name/mux_launch.sh"
done
install -m 755 "target/$target/release/leolock" "$stage/LeoLock-Enable/leolock"
install -m 644 LICENSE "$stage/LeoLock-Enable/LICENSE"
(cd "$stage" && zip -X -q package.zip LeoLock-*/* && unzip -t package.zip)
mv "$stage/package.zip" dist/LeoLock-Native.muxapp
shasum -a 256 dist/LeoLock-Native.muxapp dist/LeoLockNative.gba
