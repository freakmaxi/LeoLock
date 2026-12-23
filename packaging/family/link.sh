#!/bin/sh
exec zig cc -target aarch64-linux-gnu.2.31 -Wl,--allow-shlib-undefined "$@"
