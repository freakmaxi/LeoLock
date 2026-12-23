#!/bin/sh
# HELP: Three-minute save and exit test for LeoLockTrial2.gba only
# ICON: application
cd "$1" || exit 1
[ ! -e data/DISABLE ] || exit 0
mkdir -p data || exit 1
nohup ./leolock data /run/muos/pickles/now.json --trial </dev/null >>data/diagnostic.log 2>&1 &
exit 0
