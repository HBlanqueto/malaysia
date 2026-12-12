# Roadmap

Malaysia is being rebuilt from its foundation. Each step adds one dependency
or one Smithay feature and one result that can be seen. A step is done when it
passes `cargo fmt`, `cargo clippy -D warnings` and its run check, and is pushed
to `the-culling-branch`.

Last update: 2026-12-12.

## Where we are

**Now:** the compositor runs directly on a display and nested in a Wayland
session, apps show their menus, a HiDPI display gets a scale, whole or
fractional, a BarrierKit app leaves its frame to the compositor, a
signal stops the compositor cleanly, and every window gets the continuous
corner of macOS with an outline outside, an inner line inside and the macOS
shadow, Ctrl+Left and Ctrl+Right slide between Desktops, and a window is
dragged by its own title bar and carried along to the next Desktop, a new
window opens in a cascade, a window is resized by its own edges, and
Ctrl+Super with F, C, an arrow or R tiles the focused window at once, and
Ctrl+Up spreads the windows of the Desktop (Expansion on a key) under a strip
that shows every Desktop live, adds one with "+" and removes one with its
close button, a window spread there is dragged onto the thumbnail of
another Desktop and moves there, the window under the pointer gets a ring in
the accent colour, and Ctrl+Left and Ctrl+Right slide the spread windows to
the next Desktop while the strip stays, and the windows of Expansion move
to their slots with its spring whenever the arrangement changes, and the
strip names every Desktop and the window under the pointer shows its
title, and the strip is a material that blurs what is behind it. A window
that asks for full screen gets a Space of its own in the row, and
`malaysia-expansion` opens or closes Expansion for a launcher, and Ctrl+Alt+F
sends the window in front to full screen and back, growing in place while
the row slides, and Ctrl+Alt+Left or Right puts two windows side by side in
a Split View whose divider is dragged, and three fingers on a touchpad
open Expansion and slide the row, and the rest of Expansion is built: Alt+click
and Ctrl+digit switch inside it, a new Desktop opens as a preview by "+" and
goes before the full-screen Spaces, thumbnails are reordered and take a
dropped window into a Split View, Space enlarges a window, Ctrl+Down shows
the windows of one app, and an empty Desktop says so, and a held window
shrinks toward the strip and previews the Split View it would make, and a
released window flies to where it lands. A client on wlr-layer-shell's
Background layer is the wallpaper: it slides with every Desktop, stays behind
Expansion's spread windows, shows in the thumbnails and blurs under the
strip; `malaysia-wallpaper` draws that wallpaper with `wgpu` on Vulkan,
from a HEIC still or a looping video decoded by ferricast. The row of
workspaces of the proposal is
built; what is left of it is in «Known gaps». The proposal is in
[crates/malaysia-compositor/src/workspaces/README.md](crates/malaysia-compositor/src/workspaces/README.md). With a hardware GPU, clients draw on it through
`linux-dmabuf`. Nested, the compositor has run on the development laptop's GPU; directly
on a real display it has not run yet.

The display after step 11 (on a NixOS machine whose display reports a
180x100 mm panel at 1600x900, directly on the display, a terminal drawn at a
scale of 5/3):

![The display after step 11](screen.png)

| Step | What it adds | What can be seen | State |
|---|---|---|---|
| 1 | Smithay, event loop, Wayland socket | a window with one color, nested | done `8bbad9a` |
| 2 | DRM/KMS output through GBM and GLES | the same color, directly on a display | done `da8a2c9` |
| 3 | Logging with `tracing` | Smithay's warnings and the compositor's own messages | done `017f0a4` |
| 4 | Windows: `wl_compositor`, `wl_shm`, `xdg_shell`, `wl_output` | an app drawn on the screen | done `80a5b31` |
| 5 | Nested session: the winit backend returns and shares the frame code with DRM | the compositor inside another desktop | done `7f75682` |
| 6 | Seat: keyboard and pointer | typing in a window | done `9427c17` |
| 7a | A Nix package and a NixOS test machine | the compositor on a virtual GPU in a full Linux session | done `8c058c3` |
| 7b | Session with libseat | start from a TTY as a normal user, pause and resume on VT switch | done `447a64a` |
| 8a | Devices with udev and libinput | real keyboard and mouse, the GPU found without an argument, Ctrl+Alt+Fn and Ctrl+Alt+Backspace | done `983e166` |
| 8b | Cursor | a pointer that can be seen on a real display | done `aa62ca9` |
| review | The whole code read against Smithay's source | fixes for focus, hidden errors and a retried frame | done `afa81d4` |
| 9 | Popups: `xdg_popup` with its keyboard and pointer grab | a menu, its submenus and a context menu that stays inside the display | done `5c5d116` |
| 10 | Output scale: 1 to 4, chosen from the display's physical size and mode with mutter's rule; nested, the host's scale | windows, menus and the cursor twice as large on a HiDPI panel | done `17d9fe9` |
| 11 | Fractional scale: `wp_fractional_scale_v1` and `wp_viewporter`, and mutter's fractional rule (steps of a half, a third and a quarter that divide the mode) | a terminal drawn sharp at 5/3 | done `44fba23` |
| 12 | `limitless`, the protocol shared with BarrierKit: the `limitless_window_style_v1` global at version 1 | a BarrierKit app leaves its frame and its round corners to the compositor, which does not draw them yet | done `da4b026` |
| 13 | Signals: `calloop`'s `signals` feature, so SIGTERM, SIGINT and SIGHUP stop the event loop | `./dev.sh demo` ended with Ctrl-C, or the compositor ended with `kill`, logs the signal and leaves no socket behind | done `6c0389c` |
| review | An audit of the code on the Linux laptop | nested, the compositor stops when its host goes away and releases the keys when the host takes the keyboard; a menu whose grab is refused is closed | done |
| 14 | `ctdesign`, BarrierKit's design tokens, and the compositor's own effects module | every window cut to the continuous corner of a macOS window, with the outline outside it and the inner line inside it, in light and dark and for the main window and the others; a BarrierKit app gets the corner of its bar (all four bars are 16 in barrierkit's data, so `set_bar` gives the default 16.8 for every bar and changes nothing visible today) | done `e43b9a5` |
| 15 | the window shadow from `WINDOW_SHADOW_*` | every window casts the macOS shadow, stronger under the main window | done `2ed869e` |
| 16 | Desktops: one `Space` per Desktop | Ctrl+Left and Ctrl+Right move between them; until step 25, Ctrl+Right on the last Desktop with windows opened an empty one and an empty last Desktop went away when left | done `5837b11` |
| 17 | The slide between Desktops: an animation clock and macOS's spring from `DESKTOP_SWITCH_*` | the Desktops slide past with a fast start and a slow end, a black band of 64 between them, and a second key press mid-slide carries on from where the strip is | done `174f353` |
| 18 | `suspended` for the windows of a hidden Desktop | a client on a hidden Desktop is told it is suspended when the slide ends, gets its pending frame callbacks once, and is told it is shown again at the switch back | done `8b5cf44` |
| 19 | Interactive move: `xdg_toplevel.move` and a pointer grab | a window dragged by its own title bar | done `bbbedb9` |
| 20 | A dragged window goes along to the next Desktop | holding a window by its title bar and pressing Ctrl+Left or Ctrl+Right takes it to that Desktop, still under the pointer | done `ca36aeb` |
| 21 | Cascade placement: `WINDOW_CASCADE_STEP` and `WINDOW_CENTER_TOP` | the first window of a Desktop opens centred with a quarter of the free height above it, each next one 29 right and 29 down from the one in front, and a dialog over its parent | done `f0df1b9` |
| 22 | Interactive resize: `xdg_toplevel.resize` and a pointer grab | a window resized by dragging its own edges and corners, the opposite edge staying still | done `1ee5505` |
| 23 | Tiling by keyboard: Fill, Center, the halves and Return to Previous Size | Ctrl+Super with F, C, an arrow or R fills the display, centres the window, puts it in a half, or returns it to the frame it had before | done `219f8d3` |
| 24 | Expansion on a key: the layout fitted to macOS, the spring of ω0 25, the window drawn at a factor | Ctrl+Up spreads the windows of the Desktop with no overlap and one scale, a click picks one, Escape or Ctrl+Up again puts them back | done `6b8fa7c` |
| 25 | Expansion's strip: thumbnails of every Space, "+" and close | with Expansion open a bar slides in at the top; the pointer makes it grow and show every Desktop live; a click on one goes there, "+" adds a Desktop and the close button of a thumbnail removes one | done `dc70f98` |
| 26 | Drag a window to a Space in Expansion | a window spread in Expansion, dragged onto the thumbnail of another Desktop, moves there | done `1d0bd89` |
| 27 | The hover ring, and Ctrl+arrows inside Expansion | the window under the pointer gets a ring in the accent colour, and Ctrl+Left and Ctrl+Right slide the spread windows to the next Desktop while the strip stays | done |
| 28 | Nothing jumps in Expansion | a window released from a drag returns to its slot, the windows left move to their new slots, and closing during Ctrl+arrows shrinks both Desktops back, all with Expansion's spring; a window dropped on "+" gets a new Desktop | done |
| 29 | Text in Expansion, with `cosmic-text` | the strip names every Desktop, in its cell and under its thumbnail, a name too long for it ending in an ellipsis, and the window under the pointer shows its title in a capsule at its centre | done |
| 30 | The blur under Expansion's strip | the strip is macOS's material: what is behind it is blurred, its colour raised, a veil over it; the black band between Desktops passes under it soft | done |
| 31 | Full screen from a client's request | `foot --fullscreen`, or an app's own full-screen key, fills the display on a Space of its own right after its Desktop, with square corners, no shadow and black behind; leaving returns it to its Desktop and its frame | done |
| 32 | Expansion from a launcher | `malaysia-expansion` opens Expansion, or closes it, through the private protocol `limitless_expansion_v1`; the package installs it with a desktop entry named Expansion, for the launcher and the Dock to come | done |
| 33 | A key for full screen | Ctrl+Alt+F sends the window in front to full screen and back, as macOS's Control+Command+F; the app is not told the key | done |
| 34 | The full-screen transition | a window going full screen grows in place from its frame to the display while the row slides to its Space, and shrinks back to its frame while the row slides back, with macOS's spring | done |
| 35 | Split View with a key | Ctrl+Alt+Left or Right puts the window in front on that half of a full-screen Space and the window below it on the other, with a black divider of 12; when one leaves or closes, the other stays full screen alone | done |
| 36 | The divider of Split View | dragging the divider resizes both tiles, a tile stops at 87, a double-click makes the halves equal, and a handle on it shows which side is active | done |
| 37 | Three-finger swipes | on a touchpad, three fingers up open Expansion and down close it, sideways slide to the next entry of the row, all following the fingers and handing their speed to the springs on release | done |
| 38 | The rest of Expansion | Alt+click on a thumbnail switches and stays; Ctrl+digit goes to that Desktop; near "+" a new Desktop peeks in at the right edge and slides into the row on a click, after the last Desktop and before the full-screen Spaces; thumbnails are reordered by dragging, and a removed one closes up the row; a window dropped on a full-screen thumbnail makes a Split View; Space enlarges the window under the pointer; Ctrl+Down shows the windows of the front app (App Exposé); an empty Desktop says "No Available Windows" | done |
| 39 | Expansion as measured on macOS's third and fourth passes | a held window grows the strip at once and shrinks with the pointer's rise to .074 at the strip's edge; over a full-screen thumbnail the thumbnail shows the Split View the drop makes, the held window keeping its own width; the hover ring sits 3 outside the window; the empty Desktop's capsule fades in with the windows; the strip slides on its own spring and drops its line and shadow when Expansion closes | done |
| 40 | Expansion's drop as measured | a released window flies on its own spring back to its slot, to its miniature in the thumbnail of the Desktop it was dropped on, or into the placeholder of a full-screen Space, and changes Desktop when it lands; the strip enters 21 ms after the windows; the joined name fades out when the held window leaves a full-screen thumbnail; the placeholder is macOS's gradient; no ring while Expansion opens | done |
| 41 | `ctappearance`, BarrierKit's appearance store, read by `config/` | `color_scheme` and `reduced_motion` in `~/.config/malaysia/appearance.domain` set the frame's scheme and Reduce Motion, in place of two temporary environment variables | done |
| 42 | The store followed live, with `ctappearance`'s watch on the event loop | saving `appearance.domain` changes the frame's scheme, the accent of Expansion's rings and Reduce Motion at once, with no restart | done |
| 43 | wlr-layer-shell, with its Background layer drawn | `swaybg` shows its image under every Desktop, sliding with each one, behind the windows spread in Expansion, inside every Desktop thumbnail and the new Desktop's preview by "+", and blurred under the strip | done |
| 44 | `linux-dmabuf`, with default feedback on the renderer's render node | with a hardware GPU, `eglgears_wayland` and `vkcube` draw on it, next to `foot` on shared memory; with a software or virtual GPU the global is not offered, and a buffer that fails to import is refused | done |
| 45 | `malaysia-wallpaper`: `smithay-client-toolkit`, `wgpu` on Vulkan only and `libheif-rs` | the primary picture of a HEIC (a macOS wallpaper) fills one Background surface per display, sharp at scale 2, on RADV through `linux-dmabuf` or on lavapipe through shared memory | done |
| 46 | Video wallpapers with `ferricast-player` and VA-API | an MP4, MOV, MKV or WebM loops behind the Desktops, its NV12 frames turned to colour on the GPU with the stream's matrix and range, paced by its clock and the frame callbacks: H.264 at 1080p30 costs 6 to 7 % of a core on the GPU against 47 % in software, and one frame a second while hidden | done |
| 47 | `limitless_effects_v1`, with the `sidebar` material behind a window | Fushi's sidebar shows the desktop behind it blurred, saturated and veiled as macOS measures it, cut to the window's corner; a window that is not the main one, or one scaled in Expansion or in a thumbnail, gets the material's solid | done |
| 48 | `limitless_focus_manager_v1` at version 3, with its `wallpaper` event | a BarrierKit window takes the tint of the wallpaper behind it: the compositor averages the wallpaper under each window's frame, from a copy of one texel per 32 points taken at most once a second, and tells the window when that colour changes, as it moves, is resized or the wallpaper changes | done |
| 49 | `limitless_effects_v1` for every material and for glass effects, on any surface of a window and on its popups | a BarrierKit toolbar's glass capsules show what is under them blurred and veiled, each cut to its own corner; a window that is not the main one, or one in Expansion, gets each region's solid | done |
| 50 | A reduced fill for every material, drawn when `reduce_transparency` or `contrast` is on | with Reduce Transparency a BarrierKit window's sidebar is one flat colour, 247 in light and 20 in dark, and every other region its kind's opaque fill; BarrierKit keeps asking for the effect and leaves its own fill out | done |
| 51 | The scroll edge of `limitless_effects_v1` | in Fushi the files scrolled under the toolbar and under the path bar show blurred and toned, as under a Finder bar, instead of sharp | done |
| 52 | Small Liquid Glass: a glass region under 64 points is drawn by its own shader from `ctdesign`'s reference, with one capture at full size and no blur | Fushi's toolbar capsules and round buttons show what is under them sharp and bent at the edge, with the glass's tone and rim; in a window that is not main they take the inactive look, and with Reduce Transparency their solid fill with the same rim | done |
| 53 | Large Liquid Glass, the body: a glass region of 64 points and more in the main window blurs what is under it by its depth and takes the tone of its size, on BarrierKit `5a58ae20` | a BarrierKit glass panel shows what is under it softly blurred, more toward its centre, bent at its edge, with the glass's tone and rim; with Reduce Transparency every glass is one constant colour | done |
| 54 | A popover appears: a spring for each popup that asks for the `popover` material (step 53, the large glass, is under «After this stage») | Fushi's Edit Tags popover grows from its button with macOS's spring, its opacity following its size; a menu still appears whole at once | done |
| 56 | Drag and drop between clients: Smithay's drag grab, started from the click that the client names in `wl_data_device.start_drag`, and the drag icon | a folder dragged in Fushi carries its icon under the pointer and is dropped on another folder; Escape, a release outside every window, a Desktop switch or Expansion cancel the drag | done |
| 57 | `limitless_effects_v1` at version 2: a glass says which place it is, and the `inspector` material, on BarrierKit `3993d9fa` | in dark, Fushi's toolbar capsules take Finder's own toolbar look: darker than the generic glass, a bright rim only along the top and bottom, a dark outline at the ends, and flat with only an outline when the window is not main; its preview pane is the inspector material | done |
| 58 | `xdg_wm_dialog_v1`: a child window that says it is modal is a sheet | Fushi's Go to Folder sheet has the sheet's own soft shadow, and the window under it keeps the look of the main window, its title, its bars and its shadow, instead of going grey | done |
| 59 | wlr-layer-shell's Top and Overlay layers for `malaysia-shell`, and a work area | a panel of the shell sits over the top edge of every Desktop, takes clicks and popups, and new windows and tiles start below it; it fades out when Expansion opens | done |
| 60 | `org_kde_kwin_appmenu` and `limitless_focus_v1` at version 6 with its `menu` event, on BarrierKit `a3dfec22` | an app tells the compositor where its menus are, and the shell is told the menus of the window that has the keyboard | done |
| 61 | `malaysia-shell menubar`, the global menu bar | a bar 30 points high across the top shows the system symbol, the focused app's menus with its name in bold, and the clock; its menus open with the menu material; with no window it shows Fushi's | done |
| 62 | The menu bar in a full-screen Space, on BarrierKit `50654479` | in full screen the bar is gone; with the pointer at the top edge it slides down, and the app's title bar and window buttons come down with it | done |
| 63 | `limitless_window_style_v1` at version 2: the compositor frames every popup and draws a popover's arrow | Fushi's Edit Tags popover points at its button with macOS's arrow, its outline and shadow run around it, and menus and tooltips keep an outline and a shadow drawn by the compositor | done |
| 68 | `malaysia-shell dock` and `zwlr_foreign_toplevel_manager_v1`, private to the shell; a click on the wallpaper takes the focus from the windows | a Dock at the bottom opens apps, goes to their windows and opens the Trash; with nothing focused the bar is Fushi's, which the bar keeps running | done |
| 69 | Server-side title bars: `xdg-decoration` and `org_kde_kwin_server_decoration`, with BarrierKit's tokens and traffic lights | foot, Qt, KDE and GTK 3 apps with no header bar get macOS's title bar and can be moved, filled, resized, closed and sent to full screen by it; apps with a bar of their own get none | done |
| 70 | The menu bar with apps of other toolkits: `com.canonical.AppMenu.Registrar`, a worker that a frozen app cannot stop, and the menus of a dialog's parent | Qt and KDE apps show their menus in the bar after their name in bold; a frozen app shows only its name and the next app's menus come at once; a dialog keeps its app's menus | done |
| 71 | `malaysia-config`, the crate of the desktop's settings, and macOS's solid look without wallpaper tinting as the default | windows, title bars and apps start with macOS's neutral colours and red, yellow and green buttons; the Dock's apps and the key repeat are read from files | done |
| 72 | Reduce Transparency on by default, with the menu bar and the Dock measured under it on BarrierKit | the menu bar is #202020 in dark and #dadada in light; the Dock is near black in dark and a white veil in light; sidebars are solid | done |
| 73 | The Window menu of macOS on the menu bar, through `limitless_arrange_v1` on BarrierKit | Fill, Center, Move & Resize with its icons and Full Screen Tile join an app's Window menu, or make one; Zoom fills and returns | done |
| 74 | The menu bar over a full screen Space is black with white text, as on macOS, in light and dark | the compositor sends `bar` to the shell's menu bar while the current Desktop is a full screen Space | done |
| 75 | A full screen window with a server-side bar shows it under the menu bar when the bar comes down, and moves down with both | foot in full screen; the green button leaves full screen | done |
| 76 | Nothing goes behind the menu bar, and a window pushed against the top edge opens Expansion | a window's top edge stops under the menu bar when it is dragged, placed or resized from the top, and when the bar or the display changes; held at the top edge of the display for 180 ms, the reveal delay of the full screen bar, it opens Expansion still held, to be dropped on a Desktop or "+"; the delay is not measured on macOS | done |
| 77 | Sheets and alerts move as macOS measured: a snapshot of a closed window in `windows/closing.rs` | a modal sheet slides down 32 and fades in, and slides up and fades out when it closes; an alert fades in and, closed, shrinks to .9 as it fades; Reduce Motion skips them; menus and popovers still close in one frame; the DRM path, a real fractional scale and Reduce Motion are not seen on screen | done |
| 78 | BarrierKit `2cacc42`, and an alert grows in as macOS measured | an alert opens at .9, reaches 1.017 at 161 ms and settles at 1 by 245 ms as it fades in; the settle's curve is not measured; Fushi dims a sheet's parent itself, so the compositor adds no dim; toolbar glass edges wait for BarrierKit to reshape a toolbar on one surface | done |
| 79 | BarrierKit `17e4296`, and the Dock reads Icon Composer documents | an app with `<Icon>.icon` in the hicolor scalable folder gets its own art per icon style and tone, with BarrierKit's measured Liquid Glass and continuous corner; others keep their SVG, filtered for the style; seen in the box with Fushi's document and its SVG in default, dark, clear and tinted, light and dark; BarrierKit's Dark style with a light tone draws the Default art | done |
| 80 | BarrierKit `320b1ea`, and the Dock under Reduce Transparency as macOS measured | in dark and light the compositor washes the Dock's blurred backdrop with Rec. 709 luma, keeps a 1 pt outline over the wallpaper along the top and sides, lifts the inner top and bottom rows with a glow fading over 4 pt, and lifts the separator, whose column the shell sends as a second rect; seen in the box over red, green and stripes; light fills land within 5 of macOS, the dark fill over red is #430000 against #3b0000 (BarrierKit's fit); the menu bar stays #202020 and #dadada; the shadow is not measured | done |
| 80 | The Dock opens D-Bus activatable apps through `org.freedesktop.Application` | an entry with `DBusActivatable=true` gets `Activate`, or `Open` with file URIs, on its id's object path, and the bus starts the app; others run `Exec`, and a failed D-Bus call or a non-zero exit is written to the Dock's log; `dev.sh` puts the built binaries on the session's `PATH`; seen in the box with the stock entries (`Exec=fushi %U`, `Exec=malaysia-expansion`): the Fushi tile sends `Activate` with an empty `a{sv}` and Fushi opens a window, the Trash opens in Fushi through `Open`, and Expansion opens; not seen on screen: the log of a failed `Exec`; no activation token is sent yet | done |
| 81 | wlr-layer-shell's Bottom layer for Fushi's desktop | only the `fushi` next to the compositor may place a surface there (`dev.sh` links the one its D-Bus service starts); it is drawn over the wallpaper and under the windows, stays still while Desktops slide, is hidden in a full-screen Space and fades out when Expansion opens; its menus open over the windows; it takes clicks and drops where no window is, the keyboard when no window is left, and the menu bar then shows its menus; BarrierKit `75439a8`; seen in the box with Fushi `325ae05`: the grid at the top right, selection, both context menus, a folder opening a window, drags to and from a window, an icon moved, a click on the desktop dimming the windows and showing Fushi's menu, ⇧⌘N making a folder there; Show Desktop is still missing | done |
| 82 | BarrierKit `3735658`: the Dock wash raises the backdrop to a power before the mix | the dark Dock is #3b0000 over red (macOS #3b0000), #000b00 over green and #050505 over stripes; the light Dock is unchanged; seen in the box | done |
| 83 | `limitless_window_style_v1` version 3: `set_panel`, and a window's `set_parent` children stay above it | a panel never becomes main: the window under it keeps the active look and the menu bar keeps its menus; a floating panel stays above every window of its app; a press on a key-only-if-needed panel raises it and leaves the keyboard where it was; a panel that hides on deactivate leaves while another app or none is active and comes back at the same place; a raised window lifts its own child windows above it, as xdg-shell, mutter and KWin do; seen in the box with Fushi `e5106eb`: the View Options panel stays over Finder's window after a click on it, and ⌘2, ⌘3 and ⌘4 change the window's view with the panel open; not built: `xdg_activation_v1`, so a key-only panel cannot take the keyboard (BarrierKit asks for it on a press in a field), and a hidden panel comes back on the current Desktop | done |

Steps 1 to 8b were the first stage: the compositor runs directly on hardware
and nested in another session.

## After this stage

In the order they will be taken, one at a time. On 2026-11-26 the user asked to
take the macOS window model first, so these come before the rest:

1. Expansion, the Mission Control of this compositor: steps C to F and I of
   [crates/malaysia-compositor/src/workspaces/README.md](crates/malaysia-compositor/src/workspaces/README.md).
   Steps C, Expansion on a key, D, the strip, E, dragging a window to a
   Space, and F, the hover ring and Ctrl+arrows while Expansion is open, are
   done, and so are I, text with `cosmic-text`, and H, the swipes.
2. The spring of a tile (measured: ω0 45, ζ 1.38, 240 ms), then pairs and
   quarters, then restoring a tiled window when it is dragged away.

Liquid Glass, asked for on 2026-11-30, in this order. Steps 51 (the scroll
edge), 52 (small glass), 53 (the body of a large glass) and 54 (a popover
appears) are done:

1. The shadow of a large glass, from the outer part of the rim table, and
   a large glass in a window that is not main, once `ctdesign` gives the
   inactive look its own blur.
2. Step 55, menus and popovers as glass, as on macOS 27. Sheets and tooltips
   stay plain materials.
3. Glass containers, whose shapes merge, with Finder's spacing of about
   9 points, once BarrierKit groups its toolbar.
4. The toolbar place in light, which is not measured, and at scale 2.

Then:

1. The other layers of layer shell (Bottom, Top and Overlay), with their
   exclusive zones and keyboard focus, which the shell needs; step 43 drew
   only the Background layer.
2. `bk` returns, with its first two components: the lock screen and the
   screen capture portal.
3. Hotplug and several displays.
4. What a laptop needs: display power and idle, touchpad settings such as
   tap-to-click.
5. The rest of window management, the shell and the apps, with the first
   system-service proxy, as the `cursetools` row of the «Design» says.

Proposed on 2026-11-26 and built: full screen as a Space of its own and
Split View (steps A, B, G, J and K of the same file).

## How the desktop is put together

The decisions and the new dependencies are in the «Design» section of
[README.md](README.md). Only the process model and the menu bar's use of
`zbus` are built.

Layout, decided on 2026-11-30: `crates/` holds one crate per program
(`malaysia-compositor`, `malaysia-wallpaper`, `malaysia-shell` with a
folder per component), and inside the compositor each area has a folder of
its own, not loose files: `backend/` (DRM, winit, the scale), `config/`
(what Settings may change while it runs; today the appearance), `effects/`
(with the blur in `effects/blur/`, where the tinted blur and the glass
tests go), `protocols/` (the private globals and who may use them),
`wallpaper/`, `windows/` (placing, tiling, dragging) and `workspaces/`.
`main.rs`, `state.rs`, `handlers.rs`, `input.rs` and `spring.rs` stay at
the root.

## What macOS does (measured, 2026-11-25)

Measured on macOS 27.2.1, one 2560×1440 display at 180 Hz, with the Dock
visible (autohide off), through `NSScreen`, `CGWindowList`, the accessibility
tree and screenshots. Sizes are points. Modes tried: 2560×1440 and 1920×1080
at scale 1, 1280×720 and 960×540 at scale 2.

- **Menu bar:** 30 in every mode. It is a window of its own, not part of the
  Dock.
- **Dock (tile 59):** the Dock is 79 high and 6 above the bottom edge, and the
  area it reserves is 85, from the same bottom edge, in all modes where it
  fits. At 960×540 it shrinks to 66 high and reserves 72, and its width is the
  screen minus 36 each side. With autohide on it reserves nothing. Its pill top
  edge matches the reserved edge in the pixels.
- **Windows:** the app decides the first position, not the system. A new window
  of the same app goes 29 right and 29 down from the previous one, and a
  Finder window (700×600) and a TextEdit window (603×505) both follow it. After
  a mode change the first window opened at 316,30, that is, clamped under the
  menu bar. Why it started at x 316 is not understood.
- **Dialogs:** a sheet is centered horizontally on its window (Finder's Go to
  Folder, 460 wide, sits 120 in from a 700 wide window and 102 below its top).
  The Open panel with no window is centered horizontally and its top is
  `(screen height − panel height) / 4 + 2`: 250 at 1440 and 160 at 1080 for a
  panel 448 high. Two points only.
- **Spaces:** the switch with Control+arrow is a slide with a fast start and a
  slow end. Its timing is in the later pass below.
- **Frames:** the display link ticks every 5.556 ms (180 Hz) with a spread of
  0.03 ms over 539 frames. Screen capture saw 11.1 ms gaps in about a quarter of
  the frames, and it cannot tell if the compositor or the capture caused them.

Later pass (2026-11-26), with the tables in barrierkit
`docs/research/macos-measurements-2026-11-26.md`:

- **Scale:** every value is in points. 1920×1080 at scale 1 gives the
  2560×1440 numbers, and 1280×720 at scale 2 doubles every pixel value.
- **Window shadow:** a blurred box moved down. The main window has σ 19.5, dy 18
  and alpha .689 dark or .393 light; any other window has σ 7.75, dy 7 and alpha
  .431 or .210. Dark is about twice light.
- **Space switch:** a spring measured at ω0 23 to 24 and ζ 1.72 to 1.75, 64
  of gap between Spaces, half way at 103 to 119 ms, t90 at 319 to 331 ms and
  about 1 s until the last pixel. The token is ω0 23 and ζ 1.72, because that
  pair is half way at 109 ms and at 90 % at 327 ms, inside both ranges. Mission Control is a
  critically damped spring (ω0 25) of about 260 ms.
- **Dock:** magnification 59 to 128 in about 115 ms with a radius of influence
  of 207; auto-hide waits about 250 ms; its glass blur is about 16.
- **Wallpaper tint:** one colour per window, the average of the wallpaper under
  the frame, mixed in encoded sRGB with k about .046 (dark window background)
  and about .045 for blurring materials; light windows are not tinted.
- **Not understood:** the window open shows no scale animation, and the menu
  bar ink and Control Center ignore the light scheme.

- **Desktops and tiling (documented by Apple, not measured):** Desktops are
  added with + in Mission Control, up to 16, and a Desktop that is emptied
  stays. Control+Left and Control+Right move between them. A full-screen app
  or Split View is a Space of its own. A window can be assigned to all
  Desktops, to one, or to none. fn+Control+F, C, the arrows and R fill,
  centre, halve and restore a window. Sources:
  https://support.apple.com/guide/mac-help/mh14112/mac and
  https://support.apple.com/guide/mac-help/mchl9674d0b0/mac.

Mission Control, full screen and Split View (2026-11-26), with the tables in
barrierkit `docs/research/macos-mission-control-2026-11-26.md`:

- **Mission Control windows:** one scale for all of them, never above 1. A
  window that fits stays where it is; overlapping ones are pushed apart,
  about 13 from each other, inside an area 20 from the sides, 40 below the
  strip and 15 above the Dock. One critically damped spring, ω0 25, moves
  every window in, out and on a pick. The wallpaper is not dimmed or blurred.
  A pair is pushed along the line between its centres, both windows the same
  distance, and stacking order breaks a tie. The rule for the scale and for
  cascades is not found: the best algorithm matches 78 of 116 measured
  arrangements.
- **Spaces strip:** 40 high with the names, 146 with thumbnails of 1/16 of the
  display once the pointer enters it (a spring of ω0 16); blur σ 27.5.
- **Full screen:** the Space goes right after the Desktop the window came
  from, which was also the current one in every run. The window grows in place (ω0 25, ζ 1.4) while the row slides, about
  550 ms in all, and returns to its Desktop and its exact frame. Inside, the
  window has square corners and no shadow, on black.
- **Split View:** a black divider of 12 with no margin, a smallest tile of 87,
  no snapping; a double-click makes the halves equal.
- **Not measured:** whether a swipe follows the fingers, and anything in
  light mode or on another display size.

Not measured: banners and Notification Center, glass at slider 0, the system
switches (Reduce Transparency, Increase Contrast, Reduce Motion), mouse drag
and snap, more than one display.

## How each step is checked

On Linux the checks and `./dev.sh demo` (the nested session with a terminal)
run on the host inside `nix develop`. On a Mac, `vm.sh` gives a Linux box: Nix,
a virtual KMS display (`vkms`) for the direct backend and a headless desktop
for the nested one, with fontconfig's standard aliases and fonts for
Greek, Hebrew, Georgian, Devanagari, Persian and Japanese. `./vm.sh shot file.png` captures the virtual display.

With a device argument the compositor runs directly on that device. With no
argument it runs nested when `WAYLAND_DISPLAY` is set.

Nested input is checked without a person: the compositor runs inside a
headless sway with wayvnc, and a script sends pointer and key events over VNC.

Steps 7 and 8 need a seat, udev and a GPU, which the box of a Mac lacks. They
are checked in a NixOS virtual machine with a full Linux session, the flake's
`checks.<system>.vm` (on a Mac, `./vm.sh test dir` runs it and writes its
screenshots to `dir`). What only real hardware can prove is marked here as
**not verified on hardware** until someone runs it.

## Known gaps

- The materials (steps 47 and 49). `limitless_effects_v1` draws a material
  or a glass behind the regions a surface asks for: a window's own surface,
  its subsurfaces and its popups, each region cut to its own radius. The
  sidebar, the menu, the popover, the tooltip, the sheet and the HUD read
  `ctdesign`'s measured rows: for all but the sidebar these are
  `NSVisualEffectView`'s materials, while a real menu or popover of
  macOS 27 is glass (step 55). A sheet does not blur: it is its veil,
  opaque in light and 90 % in dark. The other eight materials draw the
  sidebar's row. A glass with no corner radius, and a glass of 64 points
  and more in a window that is not main, are still put together from
  `TOOLGROUP_BG` and the regular `MATERIAL` tier, with no saturation.
  Not drawn: the shadow of a glass, glass containers and their spacing,
  `ext-background-effect-v1` and macOS's 5 % colour layer. The scroll edge
  (step 51) is the strip of a surface along one edge, as deep as the
  client says: what is under it blurred with the pocket's 3.4 and toned with macOS's line, 0.5 c + 136 in light and
  0.4 c + 25 in dark. The three styles draw the same, as AppKit's do.
  With Reduce Transparency the strip is the window's background colour,
  opaque, in every window; macOS also draws a hairline under the toolbar
  then, which is not drawn. In a window that is not main the strip stays
  as in the main one; macOS's look there is not measured. In Expansion nothing is drawn for it and what
  is under the bar shows sharp. A bar that crosses a sidebar's
  material would tone it too. The blur keeps one width, where macOS's goes
  from 4.0 at the top to 3.3 at the edge, and the path bar's pocket is
  inferred, not measured. A surface holds one effect, so a visual and
  a glass effect on the same surface replace each other, and an effect with
  no material or style draws nothing. The blending mode is ignored: a region
  shows what is directly beneath the surface that asked, so `within_window`
  on the window's own surface and `behind_window` on a subsurface differ
  from the protocol. A region with its own radius is not cut to the
  window's corner. A thumbnail in Expansion's strip shows only the regions
  of the window's own surface.
  With `reduce_transparency` or `contrast` in `appearance.domain` nothing
  blurs and every region draws its kind's reduced fill, in a window that is
  not main too, a combination macOS's measurements do not cover. The
  sidebar's is 247 and 20, the solid of the SwiftUI sidebar under the
  system switch, which BarrierKit's ink is fitted to; the `sidebar`
  material itself measures 246 and 56. The menu's (236 and 50), the
  popover's (234 and 44), the tooltip's (246 and 56), the HUD's (228 and
  38) and the sheet's (255 and 30) are macOS's. With `contrast` the same
  fills are drawn, not macOS's Increase Contrast ones (a dark menu is 50
  where macOS's is 20): the store's two switches are read as one. Only the
  fill is the
  compositor's: the outline, the rim and the shadow of a menu, a sheet or a
  toolbar group are the client's. Expansion's strip stays its 40 % tint
  with no blur. The solid of a window that is not main is each row's
  measured inactive colour.
  A region turns from the solid to the blur when Expansion or the
  full-screen growth ends. Any client may ask for it, though the protocol
  is meant for BarrierKit's. Its cost on the GPU is not measured: each
  region is its own capture of the frame, up to 16 for a surface.
- Large glass (step 53). A regular glass of 64 points and more, in the
  main window and with a corner radius, keeps two blurred copies of what
  is under it beside the sharp capture and mixes them by depth: a Gaussian
  of 4 points one point inside the edge, 8 at the centre of a shape of 160
  points and more, read at the point the lens gives; its tone then takes
  `ctdesign`'s tone delta. A clear glass of that size is the small glass's
  drawing with a deeper lens. With Reduce Transparency every glass, small
  or large, is one constant colour, the reduced look of its style over the
  window's background: 255 and 51 for regular, 64 and 21 for clear. That is
  a deliberate departure from macOS, whose reduced glass still follows
  what is behind it: the owner asked for designed solids, not surfaces
  that are only less transparent, as macOS's are. A glass of exactly 64
  points takes the full tone delta with no blur yet, as `ctdesign`'s size
  rule gives it.
- Small glass (step 52). A glass region whose shorter side is under
  64 points is `ctdesign`'s Liquid Glass: one capture of what is under it
  at full size, read at half resolution as macOS does, moved inward by the
  lens near the edge, toned by the look of its style, regular or clear, and
  ringed by the rim table from 8 points inside to 1.25 points outside. A
  window that is not main draws the inactive look. Differences from
  macOS: the reference blurs the last point inside the edge and this does
  not; a glass has no shadow; while a popover grows or Expansion is open a
  glass is the flat veil of step 49.
- Sheets (step 58). A child window with the modal hint of `xdg-dialog-v1` is
  a sheet: its shadow is `ctdesign`'s sheet shadow, a Gaussian of 7.5 points
  moved down 7, in place of the window's, and while it is the topmost window
  its parent stays the main window for the compositor, with its shadow, its
  frame lines and its live materials, and for the app, which is told it is
  still active. The keyboard stays with the sheet. An alert's panel asks for
  the `alert` material: its window then takes the alert's flat tint, 45 in
  dark, the alert's shadow and the panel's corner of 26 points; a sheet
  likewise takes its panel's corner. A light alert is the sheet's material,
  since its tint is not measured. A sheet stays above its parent: a click on
  the parent raises the sheet with it and the keyboard goes to the sheet;
  the sheet does not move with its parent. The tiling and full screen keys
  act on the sheet, and Expansion shows it as a window of its own. A GTK or
  Qt dialog that is modal and has a parent gets the sheet's shadow too.
- The toolbar place (step 57). A glass that says it is a `toolbar_group`
  is drawn, in dark, with Finder's toolbar look in place of the generic
  one: its face is a gain and an offset on what it captures, 0.46 c + 32
  in the main window and 0.44 c + 28 otherwise; in the main window the
  first three points inside the top and the bottom edge are brighter by
  39, 10 and 6 levels, fading toward the ends, and the generic lens stays;
  the first point outside is the backdrop itself at the top and bottom and
  about a third of it at the ends. A window that is not main has no lens
  and no rim, only an outline. In light, with Reduce Transparency and for
  a glass of 64 points and more in a window that is not main, a placed
  glass is the generic one. Unmeasured, and drawn as the protocol reads:
  the outline between the top and the ends, a line of the edge's angle;
  the lens of a toolbar glass; clear glass with a place; scale 2, where a
  point is two pixels. The preview pane's `inspector` material blurs 9
  points and tints 64 %, with saturation 1.4; its fill in a light window
  that is not main and its Reduce Transparency fills were not measured and
  are the opaque tint in light and the measured not-main fill in dark.
- `malaysia-wallpaper` takes its picture as an argument: there is no
  wallpaper store or Settings yet, and the same picture fills every display
  and Desktop. To change it, start a second `malaysia-wallpaper` and end the
  first once the new picture shows; nothing does this yet. A 6400x3552 HEIC
  stays whole in video memory (91 MB) and has no mipmaps, so a video may
  shimmer in a thumbnail. Its buffer is the display's mode, which at some
  fractional scales leaves one column of the background at the edge, and a
  wallpaper whose draw fails twice stays away until its display changes.
  Each loop of a video opens its decoder again. A dynamic HEIC shows only its primary picture, and a Display
  P3 one is shown as sRGB. A video with no matrix is taken as BT.709. Only
  H.264 decodes on the GPU, and ferricast reads each frame back to the CPU
  and allocates it before it is uploaded again. A lost GPU device ends the
  client, and nothing restarts it.

- Layer shell serves only the Background layer, and only to
  `malaysia-wallpaper`: a Bottom, Top or Overlay surface, or one of another
  program such as `swaybg` (step 43 was checked with it before this), is
  closed as soon as it is created. `limitless_expansion_v1` answers only
  `malaysia-expansion`. Both are told apart by the file behind
  `/proc/<pid>/exe`, which must be the one installed beside the compositor;
  as in KWin, this stops other programs and sandboxed ones, not code of the
  same user that forks before running the real program, and a pid reused
  in between passes. Both globals are still listed to every client. One wallpaper serves every Desktop; a
  wallpaper per Desktop needs `limitless_window_style_v1.set_desktop`
  (version 5). Layer popups are not handled, and a layer surface is not
  told the output's integer scale on its own. With the strip
  grown, the wallpaper drawn in the row and in a thumbnail shares one
  element id, so both are damaged whole each frame, as windows already are.

- Any client may open or close Expansion through `limitless_expansion_v1`;
  on macOS only the Dock opens Mission Control. Limiting it to the shell
  needs `security-context-v1`, which Smithay has at the pinned rev, about 25
  lines, and it only tells sandboxed apps apart.
- Nothing exports `XDG_CURRENT_DESKTOP`, because the compositor starts no
  session, so the desktop entry of `malaysia-expansion`, shown only in
  `X-Malaysia`, shows in no menu yet. `desktop-file-validate` refuses a bare
  `Malaysia`, which is not a registered desktop name: the session must
  export `X-Malaysia`, or the name be registered with freedesktop.org. The
  entry names the icon `org.malaysia.Expansion`, which the package installs
  in colour and as a symbolic; no launcher has drawn it yet. The tool prints why it fails when the compositor
  does not offer the protocol.
- Menus have no shadow.
- A closing window disappears at once. The close animation needs a snapshot
  of the dead surface, which does not exist yet.
- Every window is cut to its window geometry, so a client's own shadow outside
  it (GTK) is not shown.
- A window whose buffer is rotated or flipped is
  drawn square.
- A window narrower or shorter than 3.5 times its corner gets Figma's shorter
  tails, a circle at twice; macOS is not measured there.
- The scheme of the frame lines and of the shadow, the accent of the rings
  and Reduce Motion come from `appearance.domain`, followed live through
  `ctappearance`'s inotify watch: each saved change restyles at once, as
  gnome-shell and KWin restyle on a scheme or accent change. A file left
  invalid mid-edit falls back to the defaults (light, blue, no Reduce
  Motion) until the next valid save, and an automatic scheme changes at its
  hour only on the next change of the file, as there is no timer. Under
  Reduce Motion every spring lands on its target at once, as gnome-shell's
  `adjustAnimationTime` does with animations off; macOS fades instead,
  which is not built. Nothing is published through
  `org.freedesktop.appearance` yet. `./dev.sh demo` reads the real store;
  the scripted checks point `MALAYSIA_CONFIG_DIR` at a folder of their own.
- A click outside an open menu closes the menu and also reaches the window
  under it, without giving that window the focus. KWin keeps that click.
- A popover (step 54) grows with macOS's spring, 312 ms and a bounce of
  0.19, from the point its positioner anchors it to, held inside its own
  rectangle. It is drawn smaller and fainter while input already uses its
  final place. Until it reaches full size its material is the flat fill.
  Nothing is drawn when it goes away, as in Finder. A popover that opens
  another popup does not carry it along, one that is unmapped and mapped
  again on the same surface does not grow again, and a client that asks for
  the material after its first picture would show whole, then grow.
- When an app closes its own menu, the keyboard focus returns to the menu's
  parent at once, so a menu opened in the same instant by another button is
  accepted, and the pointer's grab ends at once too: the pointer enters what
  is under it without waiting for a motion. A popup destroyed before one
  opened from it is a protocol error at that request, as in wlroots. A menu
  opened from a popup that has no grab is still refused. A popup with no
  grab that goes away under the pointer leaves the pointer on it until the
  next motion, and a grabbing popup that is unmapped but not destroyed keeps
  its grab.
- Placement: macOS cascades per app; here the cascade is per Desktop, for any
  client. Where the cascade starts again is not measured on macOS; ours starts
  each axis again on its own. The first window's quarter of free height comes
  from two points of the Open panel; where macOS opens the first document
  window is not understood. A window keeps its place when it is unmapped and
  mapped again or changes size. There are no reserved areas yet, so the free
  area is the whole display.
- A dialog is centred on its parent when the parent is on the same Desktop and
  already placed; otherwise it joins the cascade. Checked with a test client,
  not with a GTK or Qt dialog.
- The scale follows mutter's rule and cannot be set by hand. A 13.3 inch
  2560x1600 panel and a 14 inch 2880x1800 panel get 5/3 (KWin would give 2,
  niri 1.75), a 16 inch 2560x1600 panel 4/3, a 27 inch 4K monitor 1.5. A
  display that reports a wrong size gets a wrong scale, and one that reports
  none (a TV, a projector) gets 1.
- At 1.25 and 1.75 (a 14 inch 1920x1200 panel, for example) a decoration drawn
  as a subsurface, such as foot's title bar, sits one pixel low and loses a
  row: Smithay rounds a half pixel that way.
- A client without `wp_fractional_scale_v1` (GTK 3) draws at the next whole
  scale and is scaled down: the right size, a little soft.
- Above scale 1 a client that draws with `wl_shm` fills up to four times the
  pixels on the CPU; a GPU client through `linux-dmabuf` does not.
- A client is not told which display its cursor is on, so some toolkits draw
  the cursor at scale 1 and it looks soft above it. foot and GTK are right.
- The fallback cursor is a white square: it shows where no client sets its
  own cursor. Cursor themes come later.
- The pointer starts at the top left corner.
- An absolute pointer has run only in the machine check, as QEMU's USB
  tablet; not on a real display.
- Nested, the host draws its own cursor; the client's cursor is not shown.
- Nested works inside a Wayland session only; an X11 host is not supported.
- The compositor starts no program; a client is started by hand.
- Under logind, switching VT with Ctrl+Alt+Fn needs polkit; without it the
  switch is refused and logged.
- Displays and GPUs are read once at start: no hotplug.
- The compositor must be started from the active VT; starting it from an
  inactive one is an error.
- A display mode is trusted as the kernel reports it; one with a zero total or
  a zero refresh would panic the compositor.
- A window on a hidden Desktop gets no frame callback after the one sent with
  `suspended`, as in mutter and KWin, so a client that draws without waiting
  for that state sleeps until it is shown.
- Ctrl+Left and Ctrl+Right no longer reach apps, as on macOS.
- A pointer grab (a held button, an open menu) ends at the switch,
  and every popup of the windows left behind is closed.
- Every new window opens on the current Desktop and takes the focus, also a
  dialog or a window of an app on a hidden one, except over a full-screen
  Space (below). It is told the display's size as its bounds, as mutter and
  KWin tell the work area; there is no panel yet to leave out, the bounds
  are not sent again when the display changes, and GTK 3 does not read
  them.
- A window held by its title bar goes to another Desktop with Ctrl+Left or
  Ctrl+Right, and in Expansion a window is dragged onto the thumbnail of
  another Desktop; there is no drag to the display edge and no «Assign To». That Ctrl+arrow carries a dragged window is reported by macOS
  users, not documented by Apple and not measured.
- A dragged window released mid-slide stays still until the strip rests; a
  second key press before that makes it jump into its Desktop.
- The compositor starts a move or a resize only from the bar and the edges it
  draws; there is none with a modifier and a drag, no touch or tablet drag,
  and no snapping to the edges. Tiling is by keyboard, or a double click on
  that bar.
- The compositor tells clients it only does full screen, so an app that
  follows `wm_capabilities` hides its maximize and minimize buttons. A
  request to maximize is answered with a configure that changes nothing.
- Full screen is Ctrl+Alt+F: Alt sits where Command does on a Mac keyboard,
  and Ctrl+Super+F is already Fill, Super standing in for fn. It acts on the
  window in front of the current entry, and does nothing while Expansion
  is open. It takes Ctrl+Alt+F from the apps (Emacs's forward-sexp), and on
  a layout without a latin f, as Ctrl+Super+F, it does nothing. A browser
  sent to full screen by it hides its toolbar too:
  Wayland has one full-screen state, where macOS keeps the toolbar.
  The transition starts when the client commits its new size, so its new
  buffer is the one scaled: uniformly, to cover the rectangle between the
  two frames, and cropped to it; there is no snapshot of the old one and no
  cross-fade. All four edges follow one spring, where macOS's left and top
  edges lead a little, and the row's slide back is the Desktop switch spring
  where macOS's is near a bezier of 380 ms. While it grows the window
  keeps its corners, its frame lines and its shadow, as on macOS, and goes
  square when it fills the display; macOS also keeps the old title bar,
  which here has no snapshot to come from. Leaving starts from the whole display even for a
  window smaller than it. Only the transition of the current entry is
  animated, and Ctrl+Left or Ctrl+Right during the slide back makes the
  black place left by the Space disappear at once. A window that opens while a full-screen Space is current
  stays in that Space, above the full-screen window, when it is of the
  same app; a window of another app goes to Desktop 1, and the view follows
  it there only when its app had no other window, as macOS does for an app
  just launched. A dragged window can be carried into a full-screen Space
  with Ctrl+arrows. All of them go to the Desktop the full-screen window
  came from when it leaves or closes; macOS sends a window that leaves
  full screen while another Desktop is current to Desktop 1. In Expansion
  a full-screen Space is named by its `app_id` and has no button to leave
  full screen on its thumbnail. A portal dialog, such as Save As from
  `xdg-desktop-portal-gtk`, is another client with no parent until
  xdg-foreign, so over a full-screen app it goes to Desktop 1. While Expansion is open the black behind a full-screen window is
  not drawn. The row holds 16 entries of both kinds; with 16, a request for
  full screen is answered without the state. The bars that slide in at the
  top edge wait for the menu bar.
- The margin of tiled windows is not measured on macOS, so
  `WINDOW_TILE_MARGIN` is 0.
- A tile is applied at once, with no spring. There are no pairs, no quarters,
  and a tiled window dragged away keeps its tiled size.
- Whether macOS restores the position as well as the size, and what it does
  with a window that cannot take the size of a tile, are not measured. Ours
  restores position and size, and refuses a tile outside the client's minimum
  and maximum.
- A terminal snaps to its cells and leaves a gap at the right or bottom of its
  tile (foot: up to 5 at the right and 11 at the bottom of a half).
- An answer that arrives after a move begun meanwhile still lands the window
  on its tile.
- A tile does not follow a change of the display's size.
- A tile asked before the client has answered a Return to Previous Size saves
  the tiled frame as the previous one.
- Return to Previous Size goes back to the frame before the first tile, even
  after the window was moved or resized by hand since.
- A focus change between the end of a pointer resize and the commit of a tile
  asked meanwhile tells the client it may pick its size (0x0) before the tile
  is committed.
- A tile sends only a size, no `tiled` or `maximized` state.
- Super stands in for fn, and Ctrl+Super+F is also what macOS's
  Control+Command+F (full screen) would map to.
- The letters are matched by keysym, so a non-Latin layout has no F, C or R.
- A move started before the last commit of a resize can leave the window
  displaced by that last change of size.
- With a Qt app Smithay logs `surface missing from known popups` each time a
  menu closes. The menus work; the cause is not looked into.
- A window can be dragged until only the point held is left on the display.
  macOS keeps the title bar below the menu bar and reachable; how is not
  measured.
- After a drag the pointer focus and its position are those of one motion
  before the last, until the next motion.
- A second key press mid-slide is not measured on macOS. Ours carries the
  speed of the strip and can pass the target by at most 6 % of a Desktop.
- The spring is read when the frame is rendered, not when it is presented.
- A window wider than the display shows over the neighbouring Desktop during
  the slide.
- During the slide the pointer hits the target Desktop at its rest position.
- The gap between Desktops is a black band from `DESKTOP_GAP_COLOR`. Its colour
  was observed on macOS, not sampled. With no wallpaper yet the Desktops show
  the clear colour, so the band has little contrast.
- The slide has no touchpad gesture.
- A slide redraws the whole display on every refresh for about 1.1 s, though
  after 0.6 s the strip moves under 18 pixels. Nested, in a debug build, one
  slide costs 49 to 78 ms of CPU against 4 ms for the instant switch.
- The windows of the Desktop left keep their frame callbacks and the display
  until the strip rests.
- The top window of the Desktop left takes the shadow of a window that is not
  main at the key press; macOS is not measured there.
- Each frame that renders nothing inserts a one-shot timer to send its frame
  callbacks one refresh later; a reusable timer is not done. The last frames
  of a slide move no pixel, so each slide inserts several.
- Expansion's layout is the fit of the Mac's script, not macOS itself: within
  3 points for windows alone, pairs and chains of three, 11 to 33 off for a
  pair in a corner and far off for cascades of four or more (nine cascaded
  windows end at scale .513 where macOS gave .434).
- The margins of Expansion's area come from one display size, and the bottom
  one assumes no Dock.
- A new layout while Expansion is open (a window opened, closed or resized)
  jumps to its slots; it is not animated.
- A popup mapped while Expansion is open is drawn unscaled.
- The frame lines stay one pixel at every scale of Expansion.
- A click during Expansion's closing animation reaches the windows' real
  frames.
- Ctrl+Up, Ctrl+Down and Escape no longer reach apps while Expansion is open,
  and Ctrl+Up never does.
- Expansion has no hot corner.
- The swipes follow gnome-shell's rule, as macOS's is not measured: 300 of
  travel open Expansion all the way and 400 slide one entry, a slow release
  goes to the nearest end and a fast one one entry on, and a swipe moves at
  most one entry. Only three fingers count, and only directly on a display:
  the nested session gets no swipes from its host. Clients get no gestures
  at all, as `pointer-gestures` is not served. A swipe does not start while
  a window or the divider is dragged.
- Expansion's strip blurs what is behind it, but until there is a wallpaper
  almost nothing is: the Desktop background is flat, the windows leave the
  top before the strip covers it, and only the black band between Desktops
  and the shadows of windows pass under it. A dragged window is drawn above
  the strip. The blur works on a copy an eighth of the size, read back from
  the frame with a blit, which needs OpenGL ES 3: without it the strip is
  the flat veil. With Expansion open, twenty Ctrl+arrow slides cost the
  compositor 2.5 s of processor instead of 1.8 in a debug build, nested;
  with nothing moving behind the strip it costs nothing. Only the dark
  material is measured.
- The names in the strip are "Desktop" and a number, in English: the
  rebuild has no translations yet. Their sizes, 14 in the cell and 12 under
  the thumbnail, come from the width of macOS's ink only. The font is
  the desktop's, Adwaita Sans, which the compositor asks for by name;
  another sans font is used when it is missing, and with no font at all
  there is no text. Nothing makes it the default of the apps yet: the
  compositor starts no session, so an app draws the sans font of the
  system's fontconfig. The machine check does not install Adwaita Sans: GTK
  then draws the text editor with it, and the check, which reads that
  editor's menu and text by OCR, no longer finds them. The check's
  compositor draws its names with DejaVu Sans.
  The names in the cells go at once when the strip starts to grow, and the
  thumbnails and their names appear at their final place as it grows; the
  hand-over is not measured.
- The title of the window under the pointer shows only while nothing in
  Expansion moves, with no fade. Its capsule is a flat gray 244 at alpha
  .365, which gives the one pixel measured over yellow; macOS draws a light
  material there. A title wider than its window ends in an ellipsis. An
  empty Desktop shows "No Available Windows", in English, in the same
  capsule, as only one capsule a frame: sliding between two empty Desktops
  shows it on the current one. It fades in with the windows and goes at
  once when Expansion closes, as measured.
- Space enlarges the window under the pointer to at most its own size inside
  the area, with Expansion's spring, and Space again returns it; picking an
  enlarged window snaps it back to its slot first. The size and motion of
  macOS's preview are not measured.
- Ctrl+Down, with Expansion closed, shows the windows of the front window's
  app on the current Desktop, matched by `app_id` (by client when it has
  none), in a grid of ⌈√n⌉ columns 40 apart with the last row centred, at
  one scale up to 1, each with its title in white below it, and no strip.
  macOS measured four windows in a 2×2 grid at .768, where this gives
  about .81 for four 1200×800 windows, their titles kept inside the area; other counts, and how macOS hides
  the other apps, are not measured. The key is taken from apps, as Ctrl+Up
  is. Ctrl+arrows, digits and swipes sideways do nothing in it.
- The strip slides in on its own spring (ω0 31, ζ 1.15), 21 ms after the
  windows start (macOS: 14 to 28), and out on another (ω0 23, ζ .88), with
  them, as measured. Its line and shadow go on the first frame of a close.
- The ring of the current thumbnail and the hover ring are BarrierKit's
  accent, not macOS's blue.
  The cross of the close button is not measured. The close button shows 1 s
  after the pointer enters a thumbnail and dims while pressed, as measured.
  The black line under the strip is on the first row below it.
- Thumbnails have no shadow and no frame lines.
- More Spaces than fit run off both sides of the strip's row.
- Every client draws at full rate while the thumbnails show.
- With no wallpaper, the strip and an empty thumbnail are 8 levels apart.
- The strip does not grow when the pointer is already at the top as Expansion
  opens, until the pointer moves.
- The windows of a removed Desktop land above the heir's, and the top one
  takes the focus at close.
- Adding and removing a Desktop move the row on the strip's spring, as
  measured: a new thumbnail slides in from the right edge at full size
  while the others recentre, and a removed one vanishes at once while the
  others close up. Before the click, with the strip grown and the pointer
  within 80 of the right edge, the new Desktop's thumbnail shows half,
  centred on the edge, and the row stays; that preview, its reach and its
  motion are guesses, as macOS's is not measured, and only the last
  Desktop's removal was. A Space removed by its client while a new Desktop
  docks or peeks makes the row jump for a frame. A new Desktop goes after the last Desktop and
  before the full-screen Spaces after it. A click on another Desktop's
  thumbnail slides the row there as Expansion closes; macOS closes into it
  with no slide (measured with low confidence).
- The hover ring is 4 wide at every window scale and 3 outside the window,
  concentric with it, as measured. It does not show while Expansion opens
  or while a released window flies; when other windows move to new slots it
  shows at its rest width, where macOS shows nothing while the pointer is
  still and a scaled ring while it moves. Nested, it stays when the pointer leaves the host's window.
- Ctrl+Left, Ctrl+Right, Ctrl+digit and Alt+click are ignored while a
  window is dragged in Expansion; digits are read by key position, so
  every layout uses its top row. A click during their slide picks
  by the slot at rest. A Desktop still sliding out as Expansion opens, or an
  arrow pressed while the strip grows, can show slots of its last Expansion.
  During that slide the black band
  between Desktops passes blurred under the strip, and a Desktop left before the
  strip grew slides out under it.
- The hover ring is drawn with its window: under the shadows of the windows
  above and of the strip, and through the strip while Expansion opens.
- A window drag in Expansion starts past the kit's drag threshold of 8,
  GNOME's and GTK's default, on either axis. The strip then grows at once and
  the held window takes its slot's scale in the new layout, keeping its
  top-left corner; from there it shrinks linearly with the pointer's rise to
  .074 of its size at the strip's bottom edge, keeping its grab point, as
  measured. Below where the drag started it keeps that scale, which macOS
  was not measured on, nor with windows of another shape than the display.
  It is drawn above the strip and its ring, without the strip's
  shadow on it. A Desktop's thumbnail is not highlighted, as on macOS, and the close
  button hides during a drag. A released window flies on its own spring
  (ω0 17, ζ 1; macOS: 16 to 17), above the strip: back to its slot when
  released anywhere but a thumbnail or "+", or to its miniature in the
  thumbnail of the Desktop it was dropped on, where it lands at its old
  frame, on top. It changes Desktop when it lands, within half a point of
  the miniature (about 370 ms nested; macOS about 430, one run), so its old
  miniature stays until then and leaves in one frame, where macOS takes
  three. The windows left then move to their new slots with the spring of
  Expansion's opening, and a change that starts while windows still move
  restarts their spring from rest. A click, a new drag or a close during a
  flight lands the window at once. While a window flies it is still hit at
  its slot. Expansion stays open after a drop. Escape mid-drag closes
  Expansion, and the held window returns from under the pointer with the
  others. The window stays in its own thumbnail during the drag.
- Split View is made by its key, where the window in front takes the half
  of the arrow and the next window below it on the same Desktop, not a
  dialog, the other, or by dropping a window in Expansion anywhere in the
  column of a full-screen Space's thumbnail within the strip, on the side of
  the pointer, where Expansion stays open. The dropped window keeps its own
  width as its tile, as macOS did in one run. While it is held there the
  thumbnail shows that Split View: the app cropped to its share, a gray
  placeholder with a white "+" in the other (macOS's gradient, 70, 70, 86
  to 78, 78, 99) and both names; leaving restores it at once, and the joined
  name fades out over the returned one, falling by e every 60 ms (macOS: one
  run). Dropped there, the window flies into the placeholder at one scale,
  fitted to its width and centred, where macOS stretches it to the
  placeholder's shape, and waits there until both clients have taken their
  tiles; then the thumbnail is the live Space. macOS also makes it from the green button's menu. A dropped
  window that never answers stays in the placeholder until the next click,
  drag or close, and leaves the full-screen one at half width
  until the next Split View is made or the dropped one closes. Each window is told it is tiled on all four
  edges, with its tile's size, and not full screen; a client that keeps
  another width, as `foot` rounding to its cells, moves the gap off 12.
  While one of the two has not answered, the other waits at its own
  place; the key pressed again then sends both back. The strip names the
  Space with both `app_id`s joined by "and", in English. A tile that would
  be narrower than 87, or a window that does not fit its tile, makes the
  key do nothing. A window whose smallest width does not leave half the
  display gets a wider tile. The divider is dragged with no snapping and
  shows no resize cursor, as there is no cursor shape yet; its width is
  kept in pixels, so a change of the display's mode keeps it. A
  double-click on another Split View's divider at the same place within
  the interval also counts.
- Thumbnails are reordered by dragging them, Desktops and full-screen
  Spaces alike; the others snap to their new place with no motion, which
  macOS's is not measured. After a reorder a window leaving full screen
  still goes back to the Desktop it came from; when that Desktop is not
  right before its Space the row jumps there with no slide.
- A resize of the nested window while Expansion is open jumps to the new
  slots, as a new layout does.
- A slot can pass the margin of Expansion's area by 2 at the sides and 3 at
  the top and bottom, which is the slack of the fit.
- `foot` snaps to its cell grid at its first configure after a fractional
  scale, so it loses a few pixels of height the first time its state changes.

## Not verified

- The measured materials (2026-11-30), nested on llvmpipe in the box of
  `vm.sh` at scale 1 with Fushi on BarrierKit `ca36bcf6`: a window with no
  popup is pixel-identical before and after, light and dark. A context menu
  over flat wallpapers, read clear of the window's shadow: over black, mid
  grey and white it reads 178, 213 and 238 in light and 32, 66 and 104 in
  dark, where the measured mix gives 178, 213, 237 and 32, 66, 103; over a
  purple of 184, 88, 237 it reads 238, 193, 238 and 104, 43, 104. With Reduce
  Transparency the menu reads 236 and 50, the popover 234 and 44, the
  alert 255 and 30. Not checked: the tooltip and the HUD, the inactive
  solids, macOS's 5 % colour layer, a fractional scale, a hardware GPU and
  directly on DRM.

- Drag and drop (step 56, 2026-12-01), nested on llvmpipe in the box of
  `vm.sh` at scale 1 with Fushi on BarrierKit `ca36bcf6` and the client's
  protocol trace: a folder dropped on another is offered, entered, dropped
  and finished, and moves on disk; its icon, which Fushi places with
  `wl_surface.offset`, stays centred on the pointer; a release over the
  wallpaper, Escape and opening Expansion each cancel the source and remove
  the icon, and Escape does not reach the app. Not checked: a drag between
  two windows or two apps, a drop on a popup, a drag from inside a menu,
  which Smithay refuses because the menu's grab has another serial, a
  Desktop switch with two Desktops, a drag with no data source, the icon
  on the direct backend, where it is drawn in the frame and never on a
  plane, a second `start_drag` with the same click, and a scale above 1.

- Alerts (2026-12-07), nested on llvmpipe in the box of `vm.sh` at scale
  1 with Fushi: the Empty Trash alert asks for the `alert` material and
  reads a flat 45, 45, 46 with a corner of 26; under it the shadow is about
  one level of the token. Not checked: light, the inspector's new fills,
  the toolbar place's rim from `ctdesign`, a 64 point glass, which is now
  small.

- The menu bar's menus (2026-12-07), nested with Fushi on BarrierKit
  `b51098d3`: File and View opened from the bar show Fushi's icons, the tag
  row of coloured dots, check marks, submenu chevrons, disabled items and
  shortcuts at the right, as in its window. Not checked: headers, badges and the minimized mark on screen; another app's
  menus; light.

- The title bar in full screen (step 75, 2026-12-10). On the owner's macOS
  27.2.1, TextEdit in full screen: when the menu bar comes down (rows 0-29,
  black), the window's title bar comes under it with the lights and the
  title at the left, white in light and #1e1e1e in dark like its windowed
  bar, and the content moves down instead of being covered. In the box, foot
  in full screen shows its bar (#262626 dark, #ffffff light) under the black
  menu bar, the terminal moves down with them and back up when they hide,
  and the green button leaves full screen. Known: the box's VNC drops plain
  pointer moves until the next click, so hovering the lights was checked
  with clicks; an app that draws its own bar without set_overlay is not
  moved down yet.

- The menu bar in full screen (step 74, 2026-12-10). Measured on the owner's
  macOS 27.2.1, Reduce Transparency on, a Finder window in full screen with
  the bar pulled down: the bar is #000000 with white text in light and in
  dark, 30 high, and the window starts right under it with no line. In the
  box, foot in full screen with the bar down reads #000000 in both schemes,
  30 high. Not measured with Reduce Transparency off.

- The Window menu (step 73, 2026-12-10). In the box: KCalc, which exports no
  Window menu, gets one before Help, with Minimize greyed (no minimizing
  yet). Fushi's own Window menu takes Fill, Center, Move & Resize and Full
  Screen Tile after its Minimize and Zoom, as on macOS. Fill, Left & Right
  (foot and KCalc), Quarters, Return to Previous Size and Fushi's Zoom and
  its return moved the windows; Tile Window to Left of Screen made the Space
  "foot and org.kde.kcalc", which Expansion lists beside Desktop 1. A
  window whose minimum size is above a quarter (KCalc, Fushi at 1280x720)
  stays where it is. Known: Return to Previous Size is never greyed; the
  shell does not know which window was arranged.

- Reduce Transparency by default (step 72, 2026-12-10). Measured on the
  owner's macOS 27.2.1 with Reduce Transparency on and wallpaper tinting off,
  over black, gray, white, red and blue grounds: the menu bar is #202020 in
  dark and #dadada in light over all of them; the dark Dock is #0a, #05 and
  #02 over black, gray and white and keeps some of a ground's colour (#4d0000
  over red); the light Dock is a white veil, #757575, #b1b1b1 and #ededed over
  black, gray and white, that is #dddddd at 53 %. In the box the menu bar has
  those values, the dark Dock is #050505 and the light one #818184 over the
  dark wallpaper, where macOS would give #818181. Known: dark tint borrows
  dark's values, not measured.
  Verified 2026-12-10 in the box over solid wallpapers: the shell's Dock
  declares its plate through `limitless_effects_v1`, and the compositor
  draws it in dark under the switch from its blurred backdrop with
  `DOCK_REDUCED_MIX_DARK` (out = 0.41 c - 0.147 (R + G + B) + 10): #0a0a0a,
  #060606 and #020202 over black, gray and white, #340000 over #dc2828 and
  #000031 over #2846dc, where macOS gives #0a, #05, #02, #4d0000 and
  #00054f; the fit keeps less of a saturated ground than macOS. Light and
  the switch off are unchanged (#8796db over blue in light). Known: no rim
  or shadow; whether macOS blurs under the plate is not measured; the plate
  does not fade with the Dock when Expansion opens.

- The settings crate and the default look (step 71, 2026-12-10). Measured on
  macOS 27.2.1 with Reduce Transparency off and, only in the probe, wallpaper
  tinting off, focused or not: dark bar `#262626`, the line under it `#2e2e2e`
  and window `#1e1e1e`; light `#ffffff`, `#e5e5e5` and `#ffffff`. In the box, in
  dark, foot's bar and line and Fushi's window have those values; in light
  Fushi's window does. macOS draws the line in the first row of the content;
  here it is the last row of the bar, to cover no row of the app.
  `dock.domain` with Fushi alone took Expansion out of the Dock. Known: the
  Dock reads its file when it starts. The menu bar and the Dock have no solid
  colour on macOS with this setting, so they keep the colour they had until
  their blur is built. Not checked: a change of the key repeat, on a keyboard.

- The menu bar with other toolkits (step 70, 2026-12-10), nested on llvmpipe
  in the box of `vm.sh`: KCalc shows its name and its menus, and Quit from the
  bar ends it; stopped with SIGSTOP it shows only its name, Fushi's menus come
  within a second, and KCalc's return when it continues; Go to Folder keeps
  Fushi's menus; with Fushi's File open while KCalc opens, the bar stays
  Fushi's and the item chosen runs in Fushi. The audit of the bar against
  macOS and `main`, with what is missing, is in
  [docs/menubar-audit.md](docs/menubar-audit.md). Known: menus are filled only
  when their app comes to the front; Electron hides its menu bar when the
  Registrar exists and shows it nowhere. Not checked: Chromium, Firefox and
  LibreOffice.

- Server-side title bars (step 69, 2026-12-10), nested on llvmpipe in the box
  of `vm.sh` at scale 1 on BarrierKit `626e1fa4`: foot, KCalc, qt6ct, Mousepad and Galculator get the
  bar; GNOME Calculator, gtk4-demo, gtk3-demo and Fushi keep their own. Hover lights the buttons
  of an unfocused window, and close acts on it without raising it. Dragging,
  a double click and back, the four edges, the green button and
  Ctrl+Alt+F back, KCalc's menu and Expansion work, in dark; the look was also
  seen in light. An unfocused button is translucent, as measured on macOS over
  nine colours. Known: minimize is greyed until there is minimizing; a window
  that destroys its decoration object keeps the bar, because Smithay does not
  say so; hover and cursor are only updated when the pointer moves. Not
  checked: directly on a display, scale 2, Split View, modal sheets and
  the corners.

- The Dock and Fushi behind the bar (step 68, 2026-12-10), nested on
  llvmpipe in the box of `vm.sh` with Fushi `ee14598`: a click on the
  wallpaper greys the windows and the bar shows Fushi's menus; with foot
  focused it shows only Foot; Fushi killed comes back in about a second; New
  Fushi Window opens a window when Fushi has none. In the Dock, Fushi and
  foot go to their window, also from a Desktop to a full-screen Space,
  Expansion opens, the Trash opens in Fushi and a name shows under the
  pointer. In full screen the Dock is hidden and only the bar comes down.
  Known: New Fushi Window does nothing when Fushi has windows and none is
  focused, because BarrierKit turns it into Activate. An app whose `app_id`
  is not the name of its desktop entry gets a question mark. The Dock's
  measures are constants of the shell until `ctdesign` has them again. About
  and System Settings are greyed until they do something. Not checked:
  directly on a display, light, scale 2, more apps than fit the width.

- A dark menu's outline goes all around (step 67, 2026-12-07), nested with
  Fushi: the owner chose to darken the pixel above and below a menu at
  half the sides' strength, a departure from Finder's measured menu,
  which has none there. A bar menu's top edge now reads over a bright
  wallpaper, and a context menu's top and bottom match its sides. Not
  checked: light (unchanged), popovers (unchanged).

- The bar's menus open one point below it (step 66, 2026-12-07), nested
  with Fushi in dark: File's top edge no longer meets the bar; the point
  between them shows what is under the bar and the menu's rim runs along
  its top, as macOS draws it. Not checked: light, the open title's
  highlight, which the bar does not draw yet.

- Option alternates in the bar's menus (step 65, 2026-12-07), nested with
  Fushi: with File open, holding Option shows Close All in Close Window's
  row, and Get Summary Info, Delete Immediately and the rest in theirs,
  at the menu's normal height; letting go puts them back. Fushi's window
  stays main beside it, its sidebar unchanged. Not checked: a menu opened
  with Option already held, which starts unswapped until the next Option
  event (BarrierKit); light.

- Finder's dark menu and popover frames (step 64, 2026-12-07), nested
  with Fushi in dark: a context menu and a bar menu get the measured
  outline, darker at the sides, the light rim inside their top and the
  menu shadow; the Tags popover gets its own outline, rim and shadow. A
  bar menu open over Fushi leaves its window main: the sidebar keeps its
  glass, pixel for pixel. Not checked: the rim's rows measured against
  Finder, light (unchanged), tooltips (unchanged).

- Popup frames and the popover arrow (step 63, 2026-12-07), nested with
  Fushi: the Edit Tags popover has an arrow on its top edge pointing at
  the Tags button, with the material, the outline and the shadow following
  it, and a context menu keeps its outline and shadow. Not checked: the
  arrow on other edges or clamped near a corner, the appear spring from
  the tip, light, tooltips, a sheet opened as a popup (it gets the menu's
  shadow); serving `window_style` 3 to 9 is not done, as it
  would promise panels, cards, Dock plates and slider knobs.

- The menu bar in full screen (step 62, 2026-12-07), nested with Fushi:
  in a full-screen Space the bar is not drawn; held at the top edge the
  pointer brings it down, Fushi is sent `bar_height` 30 and `bar` 1 and
  shows its title bar and window buttons under it, and moving away sends
  `bar` 0 and hides both. Not checked: the 180 millisecond delay and the
  slide's timing, clicks through the hidden bar's place, the hide line
  against the app's own strip, a bar menu kept open, a Split View Space
  (only its first window is told), the slide between a Desktop and a
  Space.

- The menu bar (step 61, 2026-12-07), nested on llvmpipe in the box of
  `vm.sh` with Fushi and a session bus of its own: with a Fushi window it
  shows the system symbol, Fushi in bold, File to Help and the clock; with
  no window it shows the windowless Fushi's menus; File and Edit open with
  the menu material. Not checked: choosing an item (New Fushi Window did
  not open a window in the run), keyboard in an open menu, another app's
  menus, light, hover between titles, the highlight of an open title,
  shortcuts in the menus, About and Settings, which do nothing yet. The
  system symbol is a stand-in. The workspace now builds BarrierKit's Skia
  through the flake.

- The global menu wire (step 60, 2026-12-07), nested with Fushi on a
  session bus of its own: Fushi binds the appmenu manager and gives its
  window the address `:1.0`, `/MenuBar/0`, with no protocol error. The
  `menu` event reaches no client yet: the menu bar is the next step.
  `limitless_focus_v1` 6 also promises `bar`, `bar_height`, `desktop` and
  `glass`, which are not sent yet, so a BarrierKit app in full screen shows
  no title bar until the full screen step.

- Top and Overlay layers (step 59, 2026-12-07), nested on llvmpipe in the
  box of `vm.sh` at scale 1, with the shell kit's sample panel run as
  `malaysia-shell`: a 30 point bar over the top edge, a new Fushi window
  placed below it and a tile that fills from its lower edge. Not checked: a
  popup or the keyboard on the bar, a Desktop slide, Expansion's fade, full
  screen, where the bar still covers the window until the menu bar step;
  windows open before the bar maps are not moved, and a window can be
  dragged under it.

- Sheets (step 58, 2026-12-01), nested on llvmpipe in the box of `vm.sh`
  at scale 1 with Fushi: the app's trace shows the modal hint sent and the
  parent told it is active again; with the Go to Folder sheet or the Empty
  Trash alert up, the pixels outside the parent's frame equal those of the
  window alone and its title, bars and toolbar glass keep the main look;
  under the sheet's bottom edge in light the shadow is 0.167, 0.103 and
  0.029 at 2, 8 and 16 points, where the token gives 0.161, 0.099 and
  0.027, and in dark it equals the token within one level of a ground of
  27; after the sheet closes the window is the same but for 4 pixels of
  1 level; scenes with no sheet are the same bytes as before. Not checked:
  a sheet opened from a menu, whose grab may still hold the keyboard, so
  that the parent is drawn main but not told it is active until the next
  click; whether the parent draws one frame as not active when the sheet
  opens; another window between a sheet and its parent, which a click on
  the sheet leaves there; a parent that returns from full screen or a
  split to the Desktop of its sheet while Expansion is open or that
  Desktop is hidden, which is mapped over the sheet until it is focused;
  two sheets of one parent, where only the lower one is raised; a sheet
  over a tiled or full screen parent; a GTK or Qt modal dialog and the
  order of its requests; a sheet of a sheet, where only the last parent is
  main; a hint that changes on a mapped window; a sheet whose parent is on
  another Desktop, which then takes the keyboard; the shadow beside a
  sheet and on a brighter ground in dark; a scale above 1; a window that
  is active but does not hold the keyboard, inside BarrierKit.

- The toolbar place and the inspector material (step 57, 2026-12-01),
  nested on llvmpipe in the box of `vm.sh` at scale 1, with BarrierKit's
  main after `3993d9fa` and Fushi `a879904`. Tool groups over grey 0, 41,
  128 and 255 in dark read 31, 50, 91, 150 inside in the main window and
  84 and 141 over the last two otherwise; the three rows under the top
  edge are 39, 10 and 7 brighter and the ends have none; the point outside
  is the backdrop at the top and 16, 49 and 97 at an end. In Fushi the
  capsules read 50 and 45 over its bar, and the preview pane 39, 40, 38
  over the files, 37, 38, 42 in a window that is not main or with Reduce
  Transparency, and 244 in light. A client that speaks version 1 draws
  the same bytes as before: step 52's and 53's scenes and Fushi's six
  surfaces, but for single pixels of 1 level. Not checked: the place on
  vkms and on a hardware GPU; scale 2 and fractional scales, where a rim
  row is spread over neighbouring pixels; the outline along the curved
  ends against Finder's; light, where the place is the generic glass; a
  coloured backdrop, on which the gain is assumed the same for each
  channel; the inspector pane over a black and white edge and its
  saturation.

- Large glass (step 53, 2026-12-01), on llvmpipe in the box of `vm.sh` at
  scale 1 with a lab client of 160 and 300 point rounded squares. Nested:
  the centre over grey 0, 41, 128 and 255 reads 32, 63, 120, 146 in
  regular dark, 104, 131, 187, 254 in regular light and 32, 71, 154, 255
  in clear, within 1 of the model; over a black and white step the drawn
  edge is 20 points wide at the centre and 12 at 40 points deep, where the
  model gives about 20.5 and 13, and it stays within 1 pixel of the real
  edge with the step off centre, upright or lying; a glass cut by its
  window equals the whole one; lines scrolled under it leave no stale
  pixel; step 52's scene and Fushi's window, menus, popover, sheet and
  alert are the same bytes as before, but for single pixels of 1 level.
  Directly on vkms all of it is within 1 level of nested. Not checked: a
  hardware GPU and its frame time, with four blur passes for each large
  glass that is recaptured; scale 2 and a fractional scale; a rotated
  output; a glass so tall that its texture passes the GPU's limit, which
  freezes the frame; the path taken when the shader does not compile.

- Small glass (step 52, 2026-11-30), on llvmpipe in the box of `vm.sh` at
  scale 1 with a lab client of 140 by 34 capsules and Fushi on BarrierKit
  `ca36bcf6`. Nested: the centre over grey 0, 41, 128 and 255 reads 32,
  70, 134, 185 in regular dark, 102, 128, 180, 254 in regular light and
  32, 71, 154, 255 in clear, within 1 of the model; the rim is within 1
  level of `GlassRim::levels` on all four sides; over stripes the lens
  moves what `lens_offset` says; not main reads 126 and 180 over 128 and
  255 in dark, 171 and 237 in light; Reduce Transparency is flat 51 and
  255; files scrolled under Fushi's capsules leave no stale pixel. Directly
  on vkms the same window differs from the nested one by at most 1 level.
  Not checked: a fractional scale and scale 2, where the half-resolution
  read and a rim row at 2 points come in; an odd pixel height on a driver
  other than llvmpipe; a hardware GPU, where each capsule is its own
  mid-frame blit and the frame time while scrolling must be measured; the
  path taken when the shader does not compile; a rotated output.

- A popover appears (step 54, 2026-11-30), nested on llvmpipe in the box of
  `vm.sh` at scale 1 with Fushi on BarrierKit `35d59799`, captured about
  every 20 ms from the compositor's output: Edit Tags first shows small and
  faint, grows for about 130 ms with its opacity following and is still by
  about 340 ms after the press, light and dark; the toolbar's action menu
  appears whole in one frame. In three more runs every frame from the
  popover's first one differs from the one before, so no frame is held.
  Not checked: the timing against macOS (the box does not keep a steady
  frame rate, and one capture can take 100 ms under load), a popover the compositor had to
  flip, Reduce Motion, two popovers at once, one opened during a slide or
  in Expansion, a fractional scale, a hardware GPU and directly on DRM.

- The scroll edge (step 51, 2026-11-30), nested on llvmpipe in the box of
  `vm.sh` at scale 1 with Fushi on BarrierKit `86f7a069`, a folder of 48
  folders scrolled: the icons under the toolbar and under the path bar are
  blurred and toned, light and dark, also in the window under Go to
  Folder's sheet; in dark the bar reads 39, 39, 38 over a background of 36,
  37, 33, where the line gives 39.3, 39.7 and 38.1; with Reduce
  Transparency the bars are flat at 255 and 30; no pixel of the sidebar
  differs from step 49. Not checked: the leading and trailing edges (a unit test
  only), the blur's width against a macOS capture, the Reduce Transparency
  fill with an accent window colour, with Increase Contrast or under a
  tinted app, a fractional scale, a hardware GPU and directly on DRM.

- The reduced fills (step 50, 2026-11-30), nested on llvmpipe in the box of
  `vm.sh` at scale 1 with Fushi on BarrierKit `7ce6a149`, which keeps its
  requests under Reduce Transparency: the sidebar reads 247 in light and 20
  in dark, and without the setting no pixel of the sidebar differs from
  step 49. Not checked: a menu, a popover, a tooltip, a sheet and a HUD (no
  client asks for a material on them yet), the toolbar's glass (BarrierKit
  does not ask for it on Linux yet), a window that is not main and
  Expansion's strip with the setting on, the dark wallpaper tint, a
  fractional scale, a hardware GPU and directly on DRM.

- A menu that replaces another (2026-11-30), nested, with Fushi: the Edit
  Tags popover, then the same button, then the action menu, then the Group
  menu each open with no `popup_done`, Escape closes the last and Go to
  Folder's shortcut reaches the window. After Escape closes a menu, one
  motion and a press land on the button under the pointer, and the window
  is sent a motion in the same instant as the keyboard; Escape in a submenu
  closes it and leaves its menu open; Fushi ended with a menu open leaves
  the compositor running. Not checked: GTK and Qt apps, above all nested
  menus closed parent first, a menu closed while a button is held, and
  libinput directly on DRM.

- The materials and the glass (step 49, 2026-11-30), nested on llvmpipe in
  the box of `vm.sh` at scale 1, light and dark, with BarrierKit `cb88688c`
  and its `native_glass` switched on in a copy, because BarrierKit does not
  ask for glass on Linux yet: the capsules of Fushi's toolbar and of the
  `glass_effect` and `glass_toolbar` examples are blurred and veiled with
  their own corner on their subsurfaces, turn to their solids in a window
  that is not main and in Expansion, and the sidebar is unchanged. Not
  checked: a popup, a sheet and an alert (no client asks for a material on
  them yet), a fractional scale, a hardware GPU, directly on DRM, the
  NixOS machine, and every level against a macOS capture.

- The sidebar's edge mask (2026-11-30), nested on llvmpipe with Fushi over
  `Sonoma.heic`: the veil lets 14.8 % through 1 point from the window's
  left edge and under 1 % from 115 points on, in light and dark, as the
  probe in `~/src/sidebar-probe` measures on macOS 27.2, with BarrierKit's
  `MATERIAL_SIDEBAR_EDGE_*` tokens at `14aeeb2`. Not checked: the top and bottom edges, a scale other than 1, and the
  content that macOS lets in at the divider, which nothing draws yet.

- The wallpaper tint (step 48), nested on llvmpipe in the box of `vm.sh`
  with the dark scheme and `Sonoma.heic`: Fushi is sent 0x9D6B6B and its
  background turns from 30 to 41, 35, 35, where macOS's measured mix gives
  37, 35, 35; the difference is BarrierKit's tint model. Not checked: a
  moved or resized window, a video wallpaper, a fractional scale, a hardware
  GPU and directly on DRM. The `bar`, `bar_height`, `desktop` and `glass`
  events of the protocol are not sent.

- The material (step 47), nested on RADV with the dark scheme, Fushi at
  BarrierKit `6a47b0f`: the sidebar blurs the wallpaper while Fushi is the
  main window, turns to the solid when a terminal takes the focus and in
  Expansion, and Expansion's strip is pixel-identical to the step before.
  Not checked: the light scheme, levels against a macOS capture, a
  fractional scale, a resize, the strip's thumbnail of such a window,
  directly on DRM and the NixOS machine.

- The private globals (2026-11-30), nested: a copy of `malaysia-wallpaper`
  and one of `malaysia-expansion` run from another folder are refused, the
  installed ones work, and a window that opens full screen no longer ends
  the compositor. Not checked: the NixOS machine with this change, App
  Exposé after its first window closes, the close button's pressed colour
  and a sandboxed client.

- `malaysia-wallpaper` (steps 45 and 46): `SequoiaDynamic.heic` and a
  generated 1080p30 H.264 pan, against a headless sway on lavapipe and on
  RADV, and against malaysia nested in it on RADV: Expansion with the strip
  grown blurs the wallpaper under it (the mean Laplacian of the strip is 0.06
  of the wallpaper below it with the still and 0.41 with the video, 0.95
  before the strip grows), the thumbnails show it and the blur follows the
  video. Counted in the client's protocol log, nested on RADV: 60 frame
  callbacks a second while the video shows, 1 under a full-screen window and
  60 again after it, none under a second wallpaper, and no black frame in
  six captures while the second one takes over. From start to first frame
  the HEIC takes about 260 ms (190 to decode, 70 on the GPU). Not checked:
  directly on DRM, a fractional scale, a decode error in the middle of a
  video, more than one display and the NixOS machine.

- `linux-dmabuf` (step 44): nested inside a headless sway on the laptop's
  AMD GPU (radeonsi and RADV), the global on renderD128, `vkcube --wsi
  wayland` creating its buffers with `create_immed` and `eglgears_wayland`
  drawing next to `foot`. Not checked: directly on DRM, the skip on a
  software or virtual GPU (only built), and a buffer that fails to import.

- wlr-layer-shell (step 43): nested at scale 1 inside a headless sway, with
  `swaybg` showing a 1600x1000 image and `foot`: a Desktop, Expansion with
  the strip grown (the wallpaper blurred under it and in the thumbnail),
  two Desktops in the strip and a Ctrl+Right slide half way; the preview
  by "+" with `malaysia-wallpaper`. Not checked:
  directly on DRM, scale 5/3, and a wallpaper client that resizes.

- The live store (step 42): nested at scale 1 with a store of its own,
  dark to light repaints the frame with no other event, `accent =
  "purple"` turns the hover ring from (10, 130, 255) to (162, 28, 166), no
  file gives the ring of before, `reduced_motion` turns on and off live,
  and the compositor idles afterwards. Not checked: directly on DRM, the
  light scheme over Expansion (measured only in dark), and a three-finger
  swipe under Reduce Motion, which now starts from where Expansion was.

- Reduce Motion and the store (step 41): nested at scale 1, with
  `reduced_motion = true` in the store Expansion is open and at rest 40 ms
  after the key, and with no file it is still on its way; Expansion closing
  and a window going full screen were checked under the earlier variable. A swipe's
  release, a drop's flight and the strip under it are covered only by the
  checks.

- The fixes after the review against barrierkit's Mission Control: the
  way back to the Desktop of origin and a new window over a full-screen
  Space, nested at scale 1 with `foot` and `hello`. The protocol's toggle
  cancelling a swipe in progress is covered only by the checks.

- The fixes after step 40: the strip's exit spring (ζ 0.88, out in about
  210 ms and back on a quick reopen) was checked nested at scales 1 and
  5/3, the grip of a previewed window and Escape mid-drag at scale 1. A
  click on a window mapped under a still pointer, a window that dies
  while held, a flight whose Space closes, a resize of the nested window
  in Expansion, a full-screen Space opened during a move and libinput
  failing on a VT return are covered only by the tests and the checks.
- Expansion's drop (step 40): nested at scales 1 and 5/3 with `foot` and
  `hello` (the return against ω0 17 and against 25, the flight to a
  Desktop's miniature with the old miniature kept until it lands, the flight
  into the placeholder, the strip 21 to 24 ms behind the windows, the
  gradient's two ends, the joined name's fade, no ring while opening, the
  full-screen client killed during a flight, Escape during a flight), and
  the machine check. Not checked: directly on a display, against a
  high-speed capture, a client that never takes its tile.
- Expansion as measured (step 39): nested at scale 1 with `foot` and
  `hello` (the strip growing at the drag's start, the held window's height
  against the linear rule within 2 pixels, the floor, the preview on each
  side and its restore, a drop into a Split View, the capsule's fade and its
  end on Escape, the ring 5 to 8 outside the content's edge), and the
  machine check. Not checked: directly on a display, at 5/3, the strip's
  spring against a high-speed capture.
- The rest of Expansion (step 38): nested, at scales 1 and 5/3, with
  `foot` (Alt+click, Ctrl+1, the preview by "+" growing, withdrawing and
  docking, a new Desktop before a full-screen Space, a reorder, a drop
  into a Split View, Space, App Exposé with two apps, the empty Desktop's
  capsule), and the machine check, where Ctrl+2 shows that capsule on the
  new Desktop and Ctrl+1 returns. Not checked: directly on a display, a
  non-US layout, GTK 4 and Qt in a dropped Split View, a dropped client
  that never answers.
- Three-finger swipes (step 37): only in the machine check, with a virtual
  touchpad made with uinput, which swipes up, down, right and left, and by
  the tests of the tracker. Not checked: a real touchpad, its feel, and a
  swipe across a VT switch.
- The divider of Split View (step 36): nested, at scales 1 and 5/3, with
  `foot` (a drag, the stop at 87, the double-click, the handle's two
  colours, a press inside a tile), and the machine check, which drags it.
  Not checked: directly on a display.
- Split View with a key (step 35): nested, at scales 1 and 5/3, with
  `foot` (the tiles, the divider, the strip's name, leaving, closing, a
  partner that never answers, three windows), and the machine check with
  a terminal and the text editor. Not checked: directly on a display, a
  GTK 4 or Qt app in a tile.
- The full-screen transition (step 34): nested, at scales 1 and 5/3, with
  `foot`, where the window's box was followed over time, and the machine
  check. Not checked: directly on a display, where its smoothness can only
  be judged.
- The key for full screen (step 33): nested, at scales 1 and 5/3, with
  `foot`, and the machine check. Not checked: directly on a display.
- Expansion from a launcher (step 32): nested, and the machine check, which
  runs `malaysia-expansion` twice, validates its desktop entry and finds
  its icon installed. Not
  checked: directly on a display, from a real launcher.
- Full screen from a client's request (step 31): nested, at scales 1 and
  5/3, with `foot` (its key, `--fullscreen`, `kill -9` in both cases, the
  strip, a second window in the Space), and the machine check, where the
  text editor's own key enters and leaves. Not checked: directly on a
  display, a Qt app, a video player, a dialog of the full-screen window.
- The blur under the strip (step 30): nested, at scales 1 and 5/3, where
  the band between Desktops was seen blurred, and the machine check, which
  finds the strip's colour over the flat background on the virtual GPU.
  Not checked: directly on a real GPU, a window or a wallpaper behind the
  strip, and which way up the copy is on the DRM backend, which a flat
  background cannot show.
- Text in Expansion (step 29): nested, at scales 1 and 5/3, with `foot`,
  with a right-to-left title, with no fonts and with an app name too long
  for its cell, and the machine check,
  which finds a name under the second thumbnail. Not checked: directly on a
  display, a title in a script the fonts do not cover.
- The motion of the windows in Expansion after a drop, a close or a new
  window, and the drop on "+" (step 28): nested only, at scales 1 and 5/3,
  with `foot`. Not checked: directly on a display.
- The hover ring and Ctrl+arrows inside Expansion (step 27): nested only, at
  scales 1 and 5/3, with `foot`. Not checked: directly on a display.
- Dragging a window to a Space in Expansion (step 26): nested only, at scales
  1 and 5/3, with `foot`. Not checked: directly on a display.
- Expansion's strip (step 25): nested only, at scales 1 and 5/3, with
  `foot`, and the machine check, which adds a Desktop with "+" and goes to
  it by its thumbnail. Not checked: the rest directly on a display.
- Expansion on a key (step 24): nested only, at scales 1 and 5/3, with
  `foot`. Not checked: directly on a display.
- Tiling by keyboard (step 23): nested, at scale 1, with `foot` and a Qt 6
  app. Not checked: GTK 4, directly on a display, and a fractional scale.
- Interactive resize (step 22): nested, at scale 1, with `foot` and a Qt 6
  app. Not checked: GTK 4, another scale, directly on a display, and the
  frame of a window smaller than about 43 points.
- Cascade placement (step 21): nested, at scales 1 and 1.25, and the machine
  check. Not checked: a dialog of a real toolkit.
- Desktops (step 16): nested, and directly on the virtual display of the
  machine check, which switches to an empty Desktop and back.
- A dragged window carried to the next Desktop (step 20): nested only, at
  scale 1, with `foot` and with a Qt 6 app. Not checked: directly on a
  display.
- The carried window gets `wl_surface.leave` at the key press and
  `wl_surface.enter` right after, because it is taken out of one Desktop and
  put on the other.
- The slide between Desktops (step 17): nested at scale 1, on the laptop, and
  the machine check, which waits for the strip to rest. Not checked: the
  slide on a real GPU directly on a display, a fractional scale, and a VT
  switch mid-slide.
- Real hardware: nested, the compositor has run on a laptop with an AMD GPU,
  with clients that draw through `wl_shm`. Directly on a display it has only
  run on virtual ones (vkms and QEMU's virtio GPU) with software rendering,
  and with QEMU's keyboard and mouse. A real GPU driver on the direct backend,
  a touchpad and several GPUs are untested.
- The hardware cursor plane: built without `renderer_pixman`, Smithay puts a
  client's cursor on the plane only when it is an ARGB8888 `wl_shm` buffer
  drawn at exactly the output's scale, uncropped, on an untransformed output
  and no larger than the plane; the white fallback square and every other
  cursor are drawn into the frame. Which path a real display takes has not
  been observed.
- Signals on the direct backend: the stop was checked nested only.
- A second signal while the compositor is stopping: by calloop's code it stays
  blocked until the signal source is dropped at the end of `main`, and then
  ends the process with that signal's status. Not exercised.
- A refused menu grab that closes the menu: it follows the protocol and
  mutter, and was not exercised, because no client here reaches the refused
  path.
- A page flip that the kernel never reports freezes the screen until the next
  VT switch; there is no page-flip watchdog.
- If the session cannot be resumed, drawing is retried on every refresh with a
  warning each time.
- A frame lost while the session is paused, and starting from a VT that is not
  the active one.
- Scroll and the clipboard.
- Scale on a real panel: the rule was checked with mutter's own table of
  displays and on a virtual display made to report a small panel, at 5/3. A
  client's own cursor above scale 1 on the direct backend, GTK 4 and Qt 6
  were not checked.
- Menus were checked with one GTK 3 app and, nested, one Qt 6 app (FeatherPad:
  its window, menus, drag, Desktop switch and close). A popup that asks to be
  moved after it is shown is untested.
- The window frame (step 14) was checked nested only, in a headless sway at
  scales 1, 1.25 and 2; nothing of it ran directly on a display. On a Mac, two
  things are still to be measured: a capture at 2x of the uncovered pixels in row 0 of the window
  corner (15.15 computed against 16.00 measured), and whether the light inner line exists, since it cannot be seen on
  white.
- A BarrierKit app that sets its bar: the corner per bar follows the protocol
  and was not exercised with a real `bk` app. All four `WINDOW_CORNER` bars are
  16 in barrierkit's data, so `set_bar` gives the default 16.8 for every bar and
  changes nothing visible today.
- Cost of the lines element: it covers the whole window, so any damage inside
  it pays a blended shader pass. Only CPU was measured (about 52.4 to 54.6 ms
  per second, nested, 1280x800, debug build); GPU time on the laptop's panel was
  not.
- The window shadow (step 15) was checked nested only, in a headless sway at
  scales 1, 1.25 and 2, light and dark: its right side, bottom and bottom-right
  corner are within 1/255 of its mirror. Not checked: the top and left sides
  on screen (windows open at 0,0), the corner region of the shadow and the
  spread against a Mac capture, a run directly on a display, and GPU time. Its CPU
  cost under a translucent terminal scrolling below the main window was
  about 4 % (108.9 to 113.6 ms per second, debug build); idle did not change.
