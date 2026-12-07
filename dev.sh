#!/bin/sh
set -eu
[ "$#" -ge 1 ] && [ "$#" -le 2 ] && [ "$1" = demo ] || { echo "Usage: dev.sh demo [wallpaper]" >&2; exit 2; }
picture=${2:+$(realpath "$2")}
cd "$(dirname "$0")"
cargo build
mkdir -p "$XDG_RUNTIME_DIR/malaysia"
log="$XDG_RUNTIME_DIR/malaysia/demo.log"
target/debug/malaysia-compositor >"$log" 2>&1 &
compositor=$!
client=
trap 'kill "$compositor" $client 2>/dev/null || true; wait "$compositor" 2>/dev/null || true' EXIT
trap exit INT TERM
socket=
while [ -z "$socket" ]; do
    kill -0 "$compositor" 2>/dev/null || { cat "$log" >&2; exit 1; }
    sleep 0.1
    socket=$(sed -n '/listening/s/.*\(wayland-[0-9]*\).*/\1/p' "$log")
done
if [ -n "$picture" ]; then
    WAYLAND_DISPLAY=$socket target/debug/malaysia-wallpaper "$picture" &
    client=$!
fi
WAYLAND_DISPLAY=$socket target/debug/malaysia-shell menubar &
client="$client $!"
WAYLAND_DISPLAY=$socket fushi --gapplication-service &
client="$client $!"
WAYLAND_DISPLAY=$socket foot &
client="$client $!"
echo "$socket  (more clients: WAYLAND_DISPLAY=$socket <program>)"
echo "log: $log  (close the window or press Ctrl-C to end)"
wait "$compositor"
