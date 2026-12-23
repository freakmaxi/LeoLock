#!/bin/sh
# HELP: Start a 30-minute passive Pickles diagnostic. Returns to Applications.
# ICON: application

cd "$1" || exit 1
[ ! -e data/DISABLE ] || exit 0
mkdir -p data || exit 1
nohup ./leolock data /run/muos/pickles/now.json --diagnostic </dev/null >>data/diagnostic.log 2>&1 &
exit 0
