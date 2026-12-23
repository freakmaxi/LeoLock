export ZIG_GLOBAL_CACHE_DIR="$PWD/target/zig-cache"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$PWD/packaging/family/link.sh"
# Keep local paths out of the binaries.
remap="--remap-path-prefix=$PWD=/leolock --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$(rustc --print sysroot)/lib/rustlib/src/rust=/rust"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="$remap"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C linker-flavor=gcc -L native=$PWD/target/family/lib $remap"
