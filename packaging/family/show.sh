#!/bin/sh
# Use the device's display variables without changing controller DB links.
cd /run/muos/storage/application/LeoLock || exit 1
if [ -r /opt/muos/script/var/config.sh ]; then
    . /opt/muos/script/var/config.sh
    if [ "$(GET_VAR config boot/device_mode)" = 1 ]; then
        SDL_HQ_SCALER=2
        SDL_ROTATION=0
    else
        SDL_HQ_SCALER=$(GET_VAR device sdl/scaler)
        SDL_ROTATION=$(GET_VAR device sdl/rotation)
        SDL_BLITTER_DISABLED=$(GET_VAR device sdl/blitter_disabled)
        export SDL_BLITTER_DISABLED
    fi
    export SDL_ROTATION SDL_HQ_SCALER
fi
exec ./panel "$1"
