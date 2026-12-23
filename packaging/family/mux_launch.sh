#!/bin/sh
# HELP: LeoLock parent settings
# ICON: leolock
# GRID: LeoLock
cd "$1" || exit 1
mkdir -p data || exit 1
exec ./show.sh --settings >>data/panel.log 2>&1
