#!/bin/sh
# Regenerate the bundled transparent PNGs from the original Rust panel art.
set -eu
cargo run --locked --offline --features panel -- --preview
magick -size 128x128 -depth 8 rgba:target/glyph.rgba -resize 32x32 -strip PNG32:assets/glyph.png
magick -size 480x480 -depth 8 rgba:target/grid.rgba -resize 120x120 -strip PNG32:assets/grid.png
