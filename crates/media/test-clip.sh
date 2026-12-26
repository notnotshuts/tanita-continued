#!/bin/sh
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
ffmpeg -v error -f lavfi -i testsrc2=size=320x180:rate=24 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 2 -c:v libtheora -c:a libvorbis "$dir/test.ogv"
ffmpeg -v error -f lavfi -i sine=frequency=880:duration=0.1 "$dir/beep.wav"
cargo run -p media --example player --features playback -- "$dir/test.ogv" "$dir/beep.wav"
