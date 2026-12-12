#!/bin/sh
set -eu
[ "$#" -ge 1 ] && [ "$#" -le 2 ] && [ "$1" = demo ] || { echo "Usage: dev.sh demo [wallpaper]" >&2; exit 2; }
picture=${2:+$(realpath "$2")}
cd "$(dirname "$0")"
cargo build
bin=$(realpath "${CARGO_TARGET_DIR:-target}")/debug
fushi=$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services/org.malaysia.Fushi.service" /usr/share/dbus-1/services/org.malaysia.Fushi.service 2>/dev/null | head -n 1)
[ -z "$fushi" ] || ln -sf "$fushi" "$bin/fushi"
mkdir -p "$XDG_RUNTIME_DIR/malaysia"
log="$XDG_RUNTIME_DIR/malaysia/demo.log"
"$bin/malaysia-compositor" >"$log" 2>&1 &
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
PATH=$bin:$PATH WAYLAND_DISPLAY=$socket dbus-run-session -- sh -c '
    [ -z "$2" ] || "$1/malaysia-wallpaper" "$2" &
    "$1/malaysia-shell" dock &
    foot &
    exec "$1/malaysia-shell" menubar
' sh "$bin" "$picture" &
client=$!
echo "$socket  (more clients: WAYLAND_DISPLAY=$socket <program>)"
echo "log: $log  (close the window or press Ctrl-C to end)"
wait "$compositor"
