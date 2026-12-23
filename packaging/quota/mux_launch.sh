#!/bin/sh
# HELP: Shared daily quota preview. Launch only the bundled mGBA fixture.
# ICON: application
case "${1##*/}" in
    LeoLock-Quota-A) mode=--quota-a ;;
    LeoLock-Quota-B) mode=--quota-b ;;
    *) exit 1 ;;
esac
cd "$1/../LeoLock-Quota-A" || exit 1
[ ! -e data/DISABLE ] || exit 0
mkdir -p data || exit 1
if [ ! -e data/policy.json ]; then
    (set -C; printf '%s\n' '{"minutes":[3,3,3,3,3,3,3],"extra_minutes":{}}' > data/policy.json) || exit 1
fi
exec ./leolock data /run/muos/pickles/now.json "$mode" >> data/diagnostic.log 2>&1
