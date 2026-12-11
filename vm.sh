#!/bin/sh
set -eu
export PATH=/opt/podman/bin:$PATH
NAME=malaysia-dev
REPO=$(cd "$(dirname "$0")" && pwd)
VKMS=/dev/dri/by-path/platform-vkms-card
PROFILE=/root/.nix-profile

in_box() { podman exec -w /work "$NAME" "$@"; }

up() {
	podman machine list --format '{{.Running}}' | grep -q true || podman machine start
	card=$(podman machine ssh "sudo modprobe vkms enable_writeback=1 enable_cursor=1 enable_overlay=1; until [ -e $VKMS ]; do sleep 0.2; done; sudo chmod 666 $VKMS; readlink -f $VKMS")
	podman container exists "$NAME" || podman run -d --init --shm-size=1g --name "$NAME" -p 127.0.0.1:5901:5900 --device "$card" \
		-v "$REPO":/work -v malaysia-nix:/nix -v malaysia-cache:/cache -w /work \
		-e CARGO_TARGET_DIR=/cache/target -e LIBGL_ALWAYS_SOFTWARE=1 -e LIBSEAT_BACKEND=noop \
		-e NIX_CONFIG="experimental-features = nix-command flakes" \
		-e XDG_RUNTIME_DIR=/run/user/0 -e WAYLAND_DISPLAY=wayland-1 \
		-e __EGL_VENDOR_LIBRARY_FILENAMES=$PROFILE/share/glvnd/egl_vendor.d/50_mesa.json \
		-e LIBGL_DRIVERS_PATH=$PROFILE/lib/dri \
		docker.io/nixos/nix sleep infinity
	podman start "$NAME" >/dev/null
	in_box sh -c "command -v sway >/dev/null" || in_box nix profile install \
		nixpkgs#sway nixpkgs#wayvnc nixpkgs#mesa nixpkgs#dbus nixpkgs#procps \
		nixpkgs#foot nixpkgs#wayland-utils nixpkgs#mesa-demos nixpkgs#inter nixpkgs#dejavu_fonts
	in_box sh -c "command -v weston-simple-shm >/dev/null" || in_box nix profile add --impure --expr \
		'with import (builtins.getFlake "nixpkgs") {}; weston.overrideAttrs (old: { mesonFlags = lib.remove "-Dsimple-clients=" old.mesonFlags ++ ["-Dsimple-clients=shm"]; })'
	in_box sh -c "command -v xdg-user-dirs-update >/dev/null" || in_box nix profile install \
		nixpkgs#xdg-desktop-portal nixpkgs#xdg-desktop-portal-gtk nixpkgs#xdg-user-dirs nixpkgs#adwaita-icon-theme-legacy nixpkgs#shared-mime-info
	in_box sh -c "mkdir -p /root/.config/xdg-desktop-portal && printf '[preferred]\ndefault=gtk\n' >/root/.config/xdg-desktop-portal/portals.conf && xdg-user-dirs-update"
	in_box sh -c "mkdir -p /root/.local/share/icons/Box /root/.config/gtk-3.0 /root/.config/gtk-4.0 && printf '[Icon Theme]\nName=Box\nInherits=Adwaita,AdwaitaLegacy,hicolor\nDirectories=\n' >/root/.local/share/icons/Box/index.theme && for gtk in 3.0 4.0; do printf '[Settings]\ngtk-icon-theme-name=Box\n' >/root/.config/gtk-\$gtk/settings.ini; done"
	in_box sh -c "mkdir -p /etc/dbus-1 && grep -v /etc/dbus-1/session.conf $PROFILE/share/dbus-1/session.conf >/etc/dbus-1/session.conf"
	in_box sh -c "command -v fc-match >/dev/null" || in_box nix profile install \
		'nixpkgs#fontconfig^bin,out' nixpkgs#noto-fonts nixpkgs#noto-fonts-cjk-sans
	in_box sh -c "mkdir -p /etc/fonts && echo '<fontconfig><dir>$PROFILE/share/fonts</dir><include>$PROFILE/etc/fonts/conf.d</include><cachedir>/tmp/fontconfig</cachedir></fontconfig>' >/etc/fonts/fonts.conf && fc-cache -f"
	in_box pgrep -x sway >/dev/null || podman exec -d -e DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/0/bus \
		-e WLR_BACKENDS=headless -e WLR_RENDERER=pixman -e WLR_LIBINPUT_NO_DEVICES=1 "$NAME" \
		sh -c 'mkdir -p -m700 /run/user/0; exec sway >/tmp/sway.log 2>&1'
	until in_box test -S /run/user/0/wayland-1; do sleep 1; done
	in_box pgrep -x wayvnc >/dev/null || podman exec -d "$NAME" sh -c 'exec wayvnc 0.0.0.0 5900 >/tmp/wayvnc.log 2>&1'
	echo "vnc://127.0.0.1:5901"
}

shot() {
	podman machine ssh 'c=$(readlink -f '"$VKMS"') && mkdir -p /tmp/shot && rm -f /tmp/shot/shot.png && sudo podman run --rm --cap-add SYS_ADMIN --device $c -v malaysia-shot-nix:/nix -v malaysia-shot-cache:/root/.cache -v /tmp/shot:/out:z docker.io/nixos/nix nix --extra-experimental-features "nix-command flakes" shell nixpkgs#ffmpeg-headless -c sh -c "for f in bgra bgr0; do ffmpeg -y -loglevel quiet -device $c -f kmsgrab -i - -frames:v 1 -vf hwdownload,format=\$f,format=rgb24 /out/shot.png && break; done"'
	podman machine ssh 'cat /tmp/shot/shot.png' >"$1"
}

case "${1:-}" in
up) up ;;
shot) shot "${2:?usage: $0 shot <file.png>}" ;;
test)
	mkdir -p "${2:?usage: $0 test <dir>}"
	in_box nix build --option extra-system-features kvm path:.#checks.$(in_box uname -m)-linux.vm -L -o /tmp/vm
	for png in $(in_box sh -c 'cd /tmp/vm && ls *.png'); do in_box cat "/tmp/vm/$png" >"$2/$png"; done
	;;
sh) podman exec -it -w /work "$NAME" sh ;;
run) shift; in_box "$@" ;;
down) podman stop "$NAME"; podman machine stop ;;
*) echo "usage: $0 up|sh|run <cmd...>|shot <file.png>|test <dir>|down" >&2; exit 2 ;;
esac
