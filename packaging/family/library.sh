#!/bin/sh
# LeoLock library route. Never source content metadata as shell code.
app=/run/muos/storage/application/LeoLock
[ "$#" = 3 ] && [ "$3" = '@ROM@' ] && [ "$1" = '@NAME@' ] || exit 1
cfg="/opt/muos/share/info/content/@SYSTEM@/$1.cfg"
[ "$(sed -n '2p' "$cfg")" = "$2" ] || exit 1
case "$(sed -n '6p' "$cfg"):$2" in
    mu-@CORE@:@CORE@_libretro.so) host=mu ;;
    @CORE@:@CORE@_libretro.so) host=lr ;;
    *) echo "Unsupported assignment. Remove LeoLock for this title." >&2; exit 1 ;;
esac
stock="/opt/muos/script/launch/${host}-general.sh"
if [ ! -x "$app/leolock" ] || [ ! -f "$app/data/policy.json" ] || [ -e "$app/data/DISABLE" ]; then
    exec "$stock" "$@"
fi
exec "$app/leolock" "$app/data" /run/muos/pickles/now.json --library "$host" "$@" >>"$app/data/diagnostic.log" 2>&1
