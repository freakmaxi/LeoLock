# Development

[Architecture](ARCHITECTURE.md) · [Testing](TESTING.md) · [Platform notes](RESEARCH.md)

## Project rules

- Keep changes focused. Add a test for new behavior and for every fixed bug.
- LeoLock may only control games that a parent allowed one by one. It never kills an
  emulator and never installs a script for a whole folder or core.
- `src/exit.rs` saves and exits. `src/notice.rs` pauses for a warning and must always
  resume the game and restore the screen memory. Nothing else controls a real game.
- Use temporary folders in tests. Do not write to a card from the computer.
- Record device results and open questions in [Testing](TESTING.md).

## Checks

You need Rust 1.93 and SDL2. On a Mac with Homebrew, set the library path first.

```sh
export LIBRARY_PATH=/opt/homebrew/lib
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --offline --all-features --all-targets -- -D warnings
cargo test --locked --offline --all-features
```

Run Clippy and the tests again without `--all-features`. That is the worker as it is
packaged.

## Try it on the computer

Draw all screens with example values. The images are written to `target/*.ppm`:

```sh
cargo run --locked --offline --features panel -- --preview
```

List the games of a mounted card without changing anything:

```sh
cargo run --locked --offline --features panel -- --scan /Volumes/MustardOS/ROMS
```

Run the worker with a simulated emulator status:

```sh
work=$(mktemp -d)
cargo run --locked --offline -- "$work/state" "$work/now.json" &
worker=$!
for n in 0 1 2 3; do
  printf '{"name":"Demo","core":"test","folder":"test","paused":0,"menu":0,"played":%d}\n' "$n" > "$work/now.json"
  sleep 1
done
touch "$work/state/DISABLE"
wait "$worker"
cat "$work/state/usage.json"
```

## Build the package

You also need Zig 0.17.1, Python 3, zip, and Clang with ARM7TDMI support for the test
cartridge. The build links against the SDL2 library of muOS, which is not copied into
the package. Set `MUOS_INTERNAL` to a copy of the
[muOS internal files](https://github.com/MustardOS/internal/tree/2606.0_Andromeda).

```sh
rustup target add aarch64-unknown-linux-gnu aarch64-unknown-linux-musl
cargo fetch --locked
export MUOS_SDL2="$MUOS_INTERNAL/share/emulator/drastic-trngaje/libs/rg/libSDL2-2.0.so.0"
sh packaging/family/build.sh
```

The result is `dist/LeoLock-VERSION.muxapp`. `dist/` is not part of the repository. The
build adds the license texts of all linked libraries and stops if a binary contains a
path from your home folder.

After changing the lion in `src/panel/view.rs`, run `sh packaging/family/icons.sh` to
update the icons. This needs ImageMagick 7.

## Test cartridge

The build also creates `dist/LeoLockFamily.gba`, a small program that shows a timer. Copy
it to `ROMS/gba` to test limits without a real game. It then appears in Manage games.

The other folders in `packaging` belong to early experiments and are not needed for a
release, except for `packaging/trial`, which builds the cartridge.

## Release

1. Update the version in `Cargo.toml` and `Cargo.lock`, and add it to
   [the changelog](../CHANGELOG.md).
2. Run all checks from a clean checkout and build the package there.
3. Test the package on a device and record the result in [Testing](TESTING.md).
4. Tag the commit as `vVERSION` and attach the package to the release.
