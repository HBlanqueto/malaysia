# Malaysia

Malaysia is a Wayland compositor written in Rust on
[Smithay](https://github.com/Smithay/smithay).

It is being rebuilt from its foundation, one dependency at a time. Today it
draws the windows and the menus of Wayland clients that use `xdg_shell`, from
shared-memory buffers or, with a hardware GPU, `linux-dmabuf`, and gives them a keyboard and a pointer. An app's drag and drop carries its icon under the pointer. A HiDPI
display gets a scale chosen from its physical size and resolution, whole or
fractional. It tells BarrierKit apps, through `limitless_window_style_v1`, that
the compositor frames their windows, and it draws that frame on every window:
the continuous corner of macOS, an outline outside, an inner line inside and
the macOS shadow, stronger under the main window. A client on
wlr-layer-shell's Background layer, `malaysia-wallpaper`, is the wallpaper of
every Desktop; no other program may be the wallpaper. Its Bottom layer is Fushi's desktop, as Finder's on
macOS, and only the `fushi` next to the compositor may place a surface there: it stays still while Desktops
slide, is hidden in a full-screen Space and in Expansion, takes clicks and drops where no window is and the
keyboard when no window is left, and the bar then shows its menus. Show Desktop is still missing. The shell, `malaysia-shell`, may
place surfaces on the Top and Overlay layers; their exclusive zones shrink
the area where windows are placed and tiled. Its menu bar, `malaysia-shell menubar`,
shows the focused app's menus, which apps publish with `org_kde_kwin_appmenu`
and `com.canonical.dbusmenu`, with their Option alternates, one point below the bar, and the clock. Qt and KDE apps
send theirs because the bar serves `com.canonical.AppMenu.Registrar`. An app with no
menus, or one that does not answer, shows only its name, and a dialog keeps the menus of its app. A click on the wallpaper, or a Desktop with no window, gives the bar to Fushi, as
Finder on macOS; the bar starts Fushi through D-Bus and starts it again if it ends. The Dock,
`malaysia-shell dock`, shows Fushi, Expansion and foot when they are installed, the other open apps and the
Trash, with a dot under each open app; a click opens the app or goes to its last used window, on any Desktop.
An app whose desktop entry says `DBusActivatable=true` opens through `org.freedesktop.Application`, as GNOME and
Plasma do, and any other through its `Exec` line; a launch that fails is written to the Dock's log. It
draws app icons as macOS 27 does, through BarrierKit: an app that installs an Icon Composer document,
`icons/hicolor/scalable/apps/<Icon>.icon`, gets its own art for each icon style and tone, with Liquid Glass; any
other icon is its SVG, filtered for the style. It
has no blur, magnification or auto-hide yet, and hides in full screen. The shell learns the windows through
`zwlr_foreign_toplevel_manager_v1`, which lists them to no other program. In a full-screen Space the bar hides and comes down
when the pointer rests at the top edge, with the app's title bar, black with white text in light and dark, as macOS
draws it there. A window whose bar the compositor draws gets that bar back under it, and the window moves down with
both, as a macOS window does; its green button leaves full screen. The compositor
draws the outline and the shadow of an app's popups, with Finder's dark menu and popover rim and a dark menu's outline all around, and a popover's arrow. A BarrierKit app that
asks for it through `limitless_effects_v1` gets a material or a glass behind
that part of its window, of its bars or of a popup: what is under it blurred
and veiled, cut to the corner the app gives. The sidebar, menus, popovers,
tooltips and sheets use macOS's measured values, and a glass under 64 points,
such as a toolbar's capsules, is macOS's Liquid Glass: what is under it stays
sharp, bends at the edge and takes the glass's tone and rim; a larger glass
also blurs what is under it, more toward its centre, and in dark a toolbar's
capsules take Finder's own toolbar look. With Reduce Transparency each of those parts is an opaque
fill of its kind instead. What scrolls under such an app's bars is blurred
and toned, as under a Finder bar, and a popover grows from its button with
macOS's spring. A sheet has its own soft shadow, slides down and fades in, and
slides up and fades out when it closes; an alert grows from .9 past 1 and settles
as it fades in, and shrinks as it fades out; menus and popovers close at once, as Finder measured. The window under a sheet keeps
the look of the main window. A BarrierKit panel, as Finder's View Options, tells the compositor through
`limitless_window_style_v1` how it behaves, as `NSPanel`: it never becomes the main window, it floats above its
app's windows, a press does not take the keyboard to it, and it hides while another app is active. A window's
`set_parent` children stay above it when it is raised. Through `limitless_focus_manager_v1` it tells
such an app the average colour of the wallpaper behind its window, so the
app tints its background as macOS does.
It runs in two ways:

- **Directly on a display.** Started from a TTY by a normal user, it takes its
  session from libseat, finds the GPU through udev, drives the display through
  DRM/KMS and reads the keyboard and the mouse through libinput.
- **Nested.** Started inside a Wayland session, it is a window of that desktop.

[ROADMAP.md](ROADMAP.md) says which step is in progress, what is missing and
what has not been verified. The proposal for full screen, Expansion
(malaysia's Mission Control) and Split View, all of it built, is in
[crates/malaysia-compositor/src/workspaces](crates/malaysia-compositor/src/workspaces/README.md). Nested, it has run on a laptop with a real GPU;
directly on a real display it has not run yet.

## Design

How the desktop is put together was decided on 2026-11-25, after reading how
GNOME, Plasma, COSMIC, niri, Hyprland and macOS do the same; the system
services were decided on 2026-12-10, after reading GNOME, KDE, XFCE, COSMIC
and niri. Only the process model and the menu bar's use of `zbus` are built;
the roadmap says when each part comes.

| Part | Decision |
|---|---|
| Model | Separate processes. The compositor keeps capture, the lock protocol and the keyboard; the shell is a set of client processes, one per component. |
| System services | None is rewritten. NetworkManager, BlueZ, UPower, power-profiles-daemon, logind, localed and accountsservice are called through hand-written `zbus` proxies. No daemon of our own in between. |
| `cursetools` | The proxies and agents are a module of the crate that first uses them, and become the crate `cursetools`, with a feature per service, when a second crate needs them. Each function takes a `zbus::Connection` and never opens one. |
| Start | systemd user units. The compositor is one unit; most shell components are started on demand by their D-Bus name. `auth` and `lock` start with `graphical-session.target` and are restarted when they fail. |
| Agents | The `auth` component is the polkit agent (through `polkit-agent-helper-1`, by socket or the setuid binary), the NetworkManager secret agent, the BlueZ agent and the keyring prompter. It registers itself, so it cannot be D-Bus activated. |
| Notifications | The `notifications` component is our own `org.freedesktop.Notifications` server (spec 1.3), D-Bus activated. |
| Secrets | `oo7-daemon` with `pam_oo7`; `gnome-keyring` with the same prompter is the fallback. |
| Audio | The `pipewire` crate; `libpulse` through `pipewire-pulse` is the fallback. |
| Portal | Our own, from the start. Its picker is the permission to capture. Until it exists, sandboxed apps cannot capture or share the screen. Screen sharing sends dmabufs with the cursor as metadata and the damage. |
| Screenshots | The compositor serves only `ext-image-copy-capture`, checked with `grim`. A component of the shell comes later. |
| Lock screen | Our own client from the start: the `lock` component on `ext-session-lock`, with PAM and the fingerprint in a second thread. If `lock` dies the screen stays locked. The compositor never draws the lock. |
| Clipboard | The compositor serves data control. The history lives in the launcher and is off by default. |
| Privileged protocols | Data control, image capture and output management are hidden from clients that come through the security context, such as Flatpak. |
| X11 apps | `xwayland-satellite`. Smithay's X11 window manager is not used. |
| Displays | Output management written by hand. Night light through the display's gamma table; a colour matrix or a shader only where there is none. |
| Idle | `ext-idle-notify` and idle inhibit, logind's idle hint, and `org.freedesktop.ScreenSaver` for browsers. |
| Keyboard | The compositor applies the xkb layout and reads the default from localed. The menu bar shows the layout and asks for the change. Input methods are outside programs that use the standard protocol. |
| Language | Inherited from the system at login. A language per app is a variable set when the app is started, added when it is needed. |
| Settings | One process owns the settings files and announces each change on D-Bus. The compositor and the shell only listen. |

New dependencies, each added in the step that first needs it: `pipewire`
(audio and screen sharing) and `pam-client` (unlocking). `zbus` is already
in the shell. The Wayland protocols named above are in Smithay at the pinned
rev, except output management.

## Build

The compositor needs Linux. The development shell comes from Nix:

```sh
nix develop
cargo build
```

`nix build` builds it as a package.

The development shell links with `mold` and builds dependencies without
debug information: a rebuild after one changed file takes about 2 s.

`crates/` holds one crate per program: `malaysia-compositor`,
`malaysia-wallpaper` and `malaysia-shell`, with a folder per component.
`malaysia-config` holds the desktop's settings, their defaults and how they
are read, apart from the code that uses them.
Inside the compositor each area is a folder of its own: `backend/`,
`config/` (applies the settings that `malaysia-config` reads), `effects/` (the blur in
`effects/blur/`), `protocols/`, `wallpaper/`, `windows/` and `workspaces/`.

## Run

```sh
cargo run                      # nested inside a session, direct from a TTY
cargo run -- /dev/dri/card0    # directly on that DRM device, in any case
```

The compositor logs the backend it chose and the name of its Wayland socket,
normally `wayland-1`. It starts no program: clients reach it through that
name. It also logs why it stops (`stopping: …`): the host closed its window,
the quit key, or a signal (SIGTERM, SIGINT or SIGHUP). Nested, the last line
is always `the winit backend ended`; alone, it means the host went away.

`nix develop -c ./dev.sh demo` builds, starts the nested compositor and opens
the menu bar, the Dock and a terminal (`foot`) in it, on a session bus of its
own, with the built binaries on its `PATH`, so the Dock opens Expansion. Fushi appears if its D-Bus
service file is installed. Closing the window
or pressing Ctrl-C ends it.

```sh
WAYLAND_DISPLAY=wayland-1 foot
```

Directly on a display, Ctrl+Alt+Backspace quits and Ctrl+Alt+F1 to F12 switch
to another VT. In both ways Ctrl+Left and Ctrl+Right slide between Desktops
with macOS's spring, a black band of 64 between them. A window is dragged
by its own title bar, and Ctrl+Left or Ctrl+Right while it is held takes it
along to that Desktop. As on macOS, no window goes behind the menu bar: its
top edge stops under it when it is dragged, placed or resized from the top.
A window held against the top edge of the display opens Expansion, still
held, to be dropped on a Desktop or on "+".
The first window of a Desktop opens centred, a quarter of the free height
above it; each next one opens 29 right and 29 down from the one in front,
and a dialog opens over its parent. A new window is told the size of the
display (`configure_bounds`), so GTK 4 and Qt 6 apps open within it.
A window is resized by dragging its own edges and corners.
An app that asks for a server-side title bar, through `xdg-decoration` or, as
GTK 3 apps with no header bar, `org_kde_kwin_server_decoration`, gets macOS's:
32 high, with its buttons, title and corner, drawn from `ctdesign` and
`ctappearance`. Dragging it moves the window, a double click fills the display
or restores the window, the green button enters full screen, and the edges
around the window resize it. An app that draws its own bar (GTK 4, libadwaita,
BarrierKit apps) gets none, nor does a sheet or a window in full screen.
Ctrl+Super with F fills the display with the focused window, with C centres
it, with an arrow puts it in that half, and with R returns it to the frame it
had before it was tiled; Super stands in for macOS's fn. Ctrl+Shift+Super
with an arrow puts the window in that half and the one below it in the
other. The menu bar's Window menu does the same as macOS's: Fill, Center,
Move & Resize (halves, quarters, two windows side by side or stacked, four
in quarters, and back to the previous size) and Full Screen Tile, joined to
the app's own Window menu after Minimize and Zoom, or in a Window menu of
their own when the app has none. An app's Zoom fills the display and
returns.
A window that asks for full screen (`foot --fullscreen`, or the app's own
key, or Ctrl+Alt+F for the window in front) fills the display on a Space of
its own, right after its Desktop in the
row, growing in place while the row slides, and shrinks back to its frame
on that Desktop when it leaves, also after the Spaces are reordered. A new
window of another app that opens over it goes to Desktop 1, and the view
follows it when the app was just launched.
Ctrl+Alt+Left or Right puts the window in front on that half of a
full-screen Space and the window below it on the other, a black divider
between them; dragging the divider resizes both, and a double-click on it
makes them equal; when one leaves or closes, the other stays full screen
alone.
`RUST_LOG` sets the log level per module, for example
`RUST_LOG=smithay=debug`.

The compositor reads its appearance from
`~/.config/malaysia/appearance.domain`, BarrierKit's store
(`MALAYSIA_CONFIG_DIR` moves the folder), and follows it live: a saved
change applies at once. With no file the look is macOS's with Reduce
Transparency on and wallpaper tinting off: light, neutral solid windows,
sidebars and menu bar, blue accent and red, yellow and green buttons; the
Dock is a wash over its blurred backdrop that keeps the wallpaper's hue,
near black in dark and light in light, with a 1 pt outline over the
wallpaper along its top and sides, a lit inner rim and a separator lifted
from the fill, all drawn by the compositor as macOS draws them. Until the Settings app returns it is edited by hand:

```toml
color_scheme = "dark"    # light, dark or dark_tint
accent = "purple"        # the ring of Expansion's window and Desktop
reduced_motion = true    # every spring lands at once, swipes still follow
reduce_transparency = false # sidebars, the menu bar and the Dock let the desktop show
wallpaper_tinting = true # windows take some of the wallpaper's colour, in dark
traffic_lights = "accent" # standard, accent or wallpaper
```

Two more files in that folder, with their defaults:

```toml
# dock.domain, read when the Dock starts
persistent-apps = ["org.malaysia.Fushi", "malaysia-expansion", "foot"]

# keyboard.domain, followed live
repeat-delay = 200       # milliseconds
repeat-rate = 25         # keys per second
```

`color_scheme` picks the window frame and shadow; `reduced_motion` is Reduce
Motion, as GNOME and KWin do with animations off.

### First run on a real machine

Directly on a display the screen is in graphics mode, so the log cannot be
read there and a second terminal is not at hand. This starts a terminal three
seconds after the compositor, keeps the log in a file, and ends the compositor
after two minutes in case the keyboard does not answer:

```sh
(sleep 3; WAYLAND_DISPLAY=wayland-1 foot) &
timeout 120 malaysia-compositor >~/malaysia.log 2>&1
```

What it needs:

- A logind session or seatd. No group membership is needed with logind.
- The active VT: start it from the TTY that is on the screen.
- polkit, for Ctrl+Alt+F1 to F12 under logind. Without it the switch is
  refused and logged.
- `XKB_DEFAULT_LAYOUT`, for a keyboard that is not US, for example
  `XKB_DEFAULT_LAYOUT=es`.
- Adwaita Sans, the desktop's font (`adwaita-fonts` in nixpkgs). The
  compositor asks for it by name and draws with another sans font when it is
  missing. To give it to the apps too, make it the system's default sans
  font, on NixOS with
  `fonts.fontconfig.defaultFonts.sansSerif = [ "Adwaita Sans" ];`.

With a hardware GPU, clients draw on it through `linux-dmabuf`; with a
software or virtual GPU they draw on the CPU.

## Wallpaper

`malaysia-wallpaper` is the desktop's wallpaper, a client of its own that
draws with `wgpu` on Vulkan only, one wlr-layer-shell Background surface per
display, the picture filling it. It shows a HEIC still through libheif, or loops an MP4, MOV, MKV or WebM video through
[ferricast](https://github.com/SergioRibera/ferricast), H.264 decoded on the
GPU with VA-API; other codecs decode on the CPU. A video follows the
compositor's frame callbacks: covered by a full-screen window it drops to
one frame a second. Its buffer has the display's own pixels at any scale,
and a frame that fails to decode restarts the loop. To change the
wallpaper, start a second one and end the first.

```sh
nix develop -c ./dev.sh demo ~/Pictures/wallpaper.heic
WAYLAND_DISPLAY=wayland-1 malaysia-wallpaper ~/Videos/wallpaper.mp4
```

## Expansion

<img src="data/icons/hicolor/scalable/apps/org.malaysia.Expansion.svg" width="64" alt="Expansion's icon">

Expansion is malaysia's Mission Control. Its desktop entry names this icon,
`org.malaysia.Expansion`, which the launcher and the Dock will show when they
exist.

Ctrl+Up spreads the windows of the Desktop with no overlap, a click picks
one, and Escape, Ctrl+Down or Ctrl+Up again puts them back. A strip at the
top then names the Desktops, a name too long for its cell ending in an
ellipsis; when the pointer enters it, it grows and shows
every Desktop live over its name. The strip blurs what is behind it. A click on one goes there, "+" adds a Desktop and the
close button of a thumbnail removes one. A window dragged onto the thumbnail
of another Desktop moves there, one dropped on "+" gets a new Desktop, and
one released anywhere else returns to its slot. The window under the pointer gets a ring in
the accent colour and its title in a capsule, and Ctrl+Left and Ctrl+Right slide the spread windows to
the next Desktop while the strip stays.
Inside Expansion, Alt+click on a thumbnail or Ctrl with a digit goes to that
Desktop and stays; near "+" a new Desktop peeks in from the right edge and a
click slides it into the row, after the last Desktop and before the
full-screen Spaces; a
thumbnail dragged along the strip changes the order; a held window grows
the strip and shrinks as it nears it, and over a full-screen thumbnail the
thumbnail shows the Split View that dropping it there makes, on the
pointer's side, the window keeping its own width; a released window flies
back to its slot, or into the thumbnail it was dropped on, and changes
Desktop when it lands; Space
enlarges the window under the pointer and Space again returns it; an empty
Desktop says "No Available Windows". Ctrl+Down, with Expansion closed,
spreads only the windows of the app in front, with their titles below
them (App Exposé), and Ctrl+Down, Ctrl+Up or Escape ends it.

`malaysia-expansion`, a second program of the package, opens Expansion or
closes it, as Ctrl+Up does, through the private protocol
`limitless_expansion_v1`, which answers no other program; the package installs it with a desktop entry,
Expansion, and the icon above.
Directly on a display, three fingers on a touchpad up open Expansion and
down close it, and sideways slide to the next entry of the row, following
the fingers.

Progress, against the measures of macOS in BarrierKit's
[Mission Control research](https://github.com/HBlanqueto/barrierkit/blob/main/docs/research/macos-mission-control-2026-11-26.md):

- **Built:** the spread of the windows and its layout, the strip of Desktops
  and Spaces, dragging windows and thumbnails, the Split View preview, App
  Exposé, full-screen Spaces and Split View, the swipes and the private
  protocol.
- **Waits for the shell:** the menu bar and the Dock inside Expansion and in
  full screen, the bars that slide in at the top of a full-screen Space and
  «Assign To».
- **Missing:** the hot corner, the Mission Control key, the four-finger and
  pinch gestures, Spaces ordered by recent use, Show Desktop, Option to show
  every close button, several displays, and the shadow and
  corners of the windows in the strip's thumbnails.

## Check

```sh
cargo fmt --check
cargo clippy -- -D warnings
cargo test
nix build .#checks.<system>.vm
```

The last one boots a NixOS machine, logs a normal user in on a TTY, runs the
compositor directly on the virtual GPU, types into a terminal, moves the mouse
and checks the cursor, switches to another VT and back, types again, opens and closes a menu in a
text editor, sends it to full screen and back, makes a Split View and drags
its divider, opens Expansion by request and with three fingers on a virtual
touchpad, adds a Desktop and finds the "No Available Windows" capsule there
after Ctrl+2, goes to that Desktop by its thumbnail and by a swipe, and
quits. A second machine, whose display reports a small
1600x900 panel, checks that the compositor picks a scale of 5/3 and that the
cursor and a terminal are drawn at it.

On a Mac, `vm.sh` runs all of this in a Linux box that has a virtual display
and a headless desktop:

```sh
./vm.sh up
./vm.sh run nix develop -c cargo run -- /dev/dri/card0
./vm.sh shot screen.png        # capture the virtual display
./vm.sh test shots             # the NixOS machine check, with screenshots
```

The box is created with 1 GB of shared memory, because a headless compositor
keeps the `wl_shm` buffers of its output there and the default 64 MB fills up
with a few of them. A box made before that keeps 64 MB until it is created
again.

`vm.sh up` also gives the box the XDG user folders (`xdg-user-dirs-update`)
and the desktop portals, through `xdg-desktop-portal-gtk`, since malaysia has
no portal backend yet. Its icon theme inherits Adwaita, then AdwaitaLegacy,
whose full colour icons apps such as KCalc still name, then hicolor.

Its fontconfig reads the standard rules of `conf.d`, so `monospace`, `sans-serif`
and `serif` name real fonts (Noto), and the Noto and DejaVu fonts draw
Greek, Hebrew, Georgian, Devanagari, Persian and Japanese. `up`
rebuilds the font cache each time, since the Nix store gives every font folder
the same date.

## License

MIT. See [LICENSE](LICENSE).
