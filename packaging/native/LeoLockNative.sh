#!/bin/sh
# LeoLock native preview v0.4.0. Only the disposable mGBA cartridge.
app=/run/muos/storage/application/LeoLock-Enable
stock=/opt/muos/script/launch/mu-general.sh
if [ "$#" -ne 3 ] || [ "$1" != LeoLockNative ] ||
   [ "$2" != mgba_libretro.so ] || [ "$3" != /mnt/mmc/ROMS/gba/LeoLockNative.gba ]; then
    echo "Unexpected LeoLockNative assignment, no control commands sent" >&2
    exit 1
fi
if [ ! -x "$app/leolock" ] || [ ! -f "$app/data/policy.json" ] ||
   [ -e "$app/data/DISABLE" ]; then
    exec "$stock" "$@"
fi
exec "$app/leolock" "$app/data" /run/muos/pickles/now.json --native >>"$app/data/diagnostic.log" 2>&1
