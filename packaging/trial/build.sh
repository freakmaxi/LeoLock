#!/bin/sh
set -eu
mkdir -p dist target/trial
src=packaging/trial
out=target/trial
case "${1:-}" in
    family) name=LeoLockFamily; flag="-DQUOTA_TITLE=\"LEOLOCK TEST\"" ;;
    native) name=LeoLockNative; flag="-DQUOTA_TITLE=\"LEOLOCK NATIVE\"" ;;
    A|B) name=LeoLockQuota$1; flag="-DQUOTA_TITLE=\"LEOLOCK TEST $1\"" ;;
    "") name=LeoLockTrial2; flag=-UTEST ;;
    *) exit 1 ;;
esac
clang --target=arm-none-eabi -mcpu=arm7tdmi -marm -c "$src/entry.s" -o "$out/entry.s.o"
clang --target=arm-none-eabi -mcpu=arm7tdmi -marm -O2 -ffreestanding "$flag" -c "$src/screen.c" -o "$out/screen.c.o"
lld="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/rust-lld"
"$lld" -flavor gnu -T "$src/cart.ld" --oformat=binary "$out/entry.s.o" "$out/screen.c.o" -o "$out/cart.bin"
python3 - "$name" <<'PY'
from pathlib import Path
import zlib,sys
b=bytearray(Path("target/trial/cart.bin").read_bytes())
assert b[3]==0xea and b[0xb2]==0x96 and len(b)<32768
b[0xbd]=(-sum(b[0xa0:0xbd])-25)&255
b.extend(bytes(32768-len(b)))
Path("dist/"+sys.argv[1]+".gba").write_bytes(b)
print("Trial ROM CRC32: %08X"%zlib.crc32(b))
PY
