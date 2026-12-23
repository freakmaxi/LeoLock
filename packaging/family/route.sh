#!/bin/sh
# LeoLock 0.5.0 per-title launcher. No input or process interception.
app=/run/muos/storage/application/LeoLock
stock=/opt/muos/script/launch/mu-general.sh
if [ "$#" -ne 3 ] || [ "$1" != '@TITLE@' ] || [ "$2" != mgba_libretro.so ] ||
   [ "$3" != '/mnt/mmc/ROMS/gba/@FILE@' ]; then
    echo "Unexpected game assignment, remove the LeoLock override" >&2
    exit 1
fi
if [ ! -x "$app/leolock" ] || [ ! -f "$app/data/policy.json" ] ||
   [ -e "$app/data/DISABLE" ]; then
    exec "$stock" "$@"
fi
exec "$app/leolock" "$app/data" /run/muos/pickles/now.json @MODE@ >>"$app/data/diagnostic.log" 2>&1
