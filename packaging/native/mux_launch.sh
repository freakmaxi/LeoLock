#!/bin/sh
# HELP: Manage the LeoLockNative test ROM launch override only.
# ICON: application
base=${1%/}
case "${base##*/}" in
    LeoLock-Enable) action=--enable-native; success="LeoLockNative enabled" ;;
    LeoLock-Remove) action=--remove-native; success="LeoLockNative override removed" ;;
    *) exit 1 ;;
esac
cd "$base/../LeoLock-Enable" || exit 1
mkdir -p data || exit 1
if ./leolock "$action" >>data/setup.log 2>&1; then
    message=$success
else
    message="LeoLock setup failed. Check data/setup.log"
fi
if [ -x /opt/muos/frontend/muxmessage ]; then
    /opt/muos/frontend/muxmessage 0 "$message"
    sleep 3
fi
