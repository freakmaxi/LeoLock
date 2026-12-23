#!/bin/sh
set -eu
target=aarch64-unknown-linux-musl
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
sh packaging/trial/build.sh A
sh packaging/trial/build.sh B
cart_crc() {
    python3 -c 'import sys,zlib; print("%08X"%zlib.crc32(open(sys.argv[1],"rb").read()))' "dist/LeoLockQuota$1.gba"
}
LEOLOCK_A_CRC=$(cart_crc A)
LEOLOCK_B_CRC=$(cart_crc B)
export LEOLOCK_A_CRC LEOLOCK_B_CRC
cargo build --release --locked --offline --target "$target"
stage=$(mktemp -d)
for name in LeoLock-Quota-A LeoLock-Quota-B;do
    mkdir "$stage/$name"
    install -m 755 packaging/quota/mux_launch.sh "$stage/$name/mux_launch.sh"
done
install -m 755 "target/$target/release/leolock" "$stage/LeoLock-Quota-A/leolock"
install -m 644 LICENSE "$stage/LeoLock-Quota-A/LICENSE"
(cd "$stage" && zip -X -q package.zip LeoLock-Quota-*/* && unzip -t package.zip)
mv "$stage/package.zip" dist/LeoLock-Quota.muxapp
shasum -a 256 dist/LeoLock*Quota*
