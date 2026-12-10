# The menu bar: macOS, `main` and `the-culling-branch`

Audit of 2026-12-10. It compares the old menu bar (`main` at `58fe07c`, 8,304
lines) with the new one (`the-culling-branch` at `6f40ae5`, 642 lines plus the
layer and window list it shares with the Dock), and both with macOS 27.2.1.

**Fixed on 2026-12-10, after the audit:** findings 1, 2, 3, 4, 5, 6, 8 and 9 in
the new branch. Their text below and the table «Against macOS» say how the bar
was at `6f40ae5`.

How to read the evidence:

- **Tested**: seen on screen in the box of `vm.sh`.
- **Read**: checked line by line in the code.
- **Reported**: found by one reader of the code and not checked a second time.

## What this repo does

malaysia is a desktop for Linux that looks and works like macOS. Its menu bar
shows the menus of the app in front, a system menu and the clock. The load
assumed is one person's desktop that runs for days, with dozens of apps, some
of them slow or broken.

A short glossary:

- **D-Bus**: the message system that Linux programs use to talk to each other.
- **dbusmenu**: the format in which an app sends its menus over D-Bus.
- **Registrar**: a D-Bus name (`com.canonical.AppMenu.Registrar`) that says
  "this desktop has a global menu bar".
- **Modal dialog**: a window that blocks its parent, such as Go to Folder.

## Was it right in `main`?

Mostly yes in its idea, not in its details. It read both kinds of Linux menu
(dbusmenu and GTK's), gave each app a Mac-shaped app menu and kept D-Bus out
of the compositor. Its serious bugs are in what a menu command does: it can
delete, kill or close the wrong thing (findings 11 to 15).

The new branch has a clean base and the better idea of who owns the bar, but
it is far from complete, and today almost only BarrierKit apps feed it
(finding 3).

## Findings

### Must fix

Numbers 1 to 4 are in the new branch. Numbers 11 to 14 are in `main`: fix them
when that part is rebuilt, and do not copy that code.

1. **One frozen app freezes everybody's menus** (`crates/malaysia-shell/src/menubar/bus.rs`, `run`) (Read)
   - **What this is:** One worker asks the app in front for its menus, one request after another.
   - **Problem:** It waits up to 25 seconds for each answer, and asks at least twice. Go from a frozen app to a healthy one, and the bar keeps old menus for about 50 seconds. `main` has the same queue with shorter waits (`dbusmenu.rs:484`).
   - **Fix:** Drop the request in progress when a new app comes to the front, and give each call a limit of about 1 second.
   - **If we skip it:** One broken app makes the whole bar look broken.

2. **A click can run a command in another app** (`bus.rs`, `Request::Click`) (Read)
   - **What this is:** Choosing a menu item sends its number to the app.
   - **Problem:** The number goes to the app the worker follows at that moment, not to the app whose menu was shown. Apps use the same small numbers. If the focus changes before the click is handled, item 9 of one app runs item 9 of another.
   - **Fix:** Keep the app's address with the menus shown and send it with the click.
   - **If we skip it:** Rarely, but without warning, the wrong command runs. It could be Close or Delete.

3. **Qt, KDE and Chromium apps never send their menus** (missing in `malaysia-shell menubar`) (Tested)
   - **What this is:** These apps look for the Registrar once, when they start. If it is not there, they keep their menus inside the window.
   - **Problem:** The new bar does not offer it. KCalc shows only its name in the bar. With the name taken by a test tool, the same KCalc sent its menus and the bar showed them.
   - **Fix:** The bar takes that D-Bus name at start, before any app opens.
   - **If we skip it:** The global menu only works for Fushi and other BarrierKit apps. Note: Electron has an open bug and hides its menu when the Registrar exists ([PR 54629](https://github.com/electron/electron/pull/54629)).

4. **A dialog takes the app's menus away** (`crates/malaysia-compositor/src/protocols/focus.rs`, `send_menu`) (Tested)
   - **What this is:** The compositor tells the bar which window has the keyboard and where its menus are.
   - **Problem:** A dialog has no menus of its own. Open Go to Folder in Fushi: File, Edit and the rest vanish and only the name stays. In `main` a modal dialog even turns the bar into "Desktop".
   - **Fix:** For a sheet, send the address of its parent window. `main_window` already finds it.
   - **If we skip it:** The bar jumps each time a dialog opens or closes.

11. **Empty Trash can delete files that are not in the Trash** (`main`: `malaysia-shell/src/trash.rs:29`, `:111`) (Read)
    - **What this is:** It erases what is inside the Trash of each disk.
    - **Problem:** It follows links and never checks who made the folder. A USB stick with a fake Trash that points to your Documents makes it delete your Documents.
    - **Fix:** Accept only real folders, not links, that belong to the user. Add a test with a link.
    - **If we skip it:** Data loss that cannot be undone.

12. **Force Quit can kill the wrong app** (`main`: `dialogs.rs:306`, `:316`) (Read)
    - **What this is:** A list of open apps, with one selected.
    - **Problem:** It remembers the row number, not the app. With the second row selected, if the first app closes, the next app slides into the selection and Enter kills it.
    - **Fix:** Remember the app, and clear the selection when that app goes.
    - **If we skip it:** Unsaved work is lost in an app nobody chose.

13. **Restart, Shut Down and Log Out do not ask apps to close** (`main`: `dialogs.rs:128`, `power.rs:43`) (Read)
    - **What this is:** A dialog counts down 60 seconds and calls the system.
    - **Problem:** No app gets the chance to say "you have unsaved changes".
    - **Fix:** Ask every window to close first, and stop if one stays open, as macOS does.
    - **If we skip it:** Work is lost after one click and a coffee.

14. **Quit can close other apps' windows** (`main`: `focused.rs:196`, `:375`) (Read)
    - **What this is:** Quit closes every window with the same app name.
    - **Problem:** A window with no app name matches every other window with no app name.
    - **Fix:** With an empty name, close only the window in front.
    - **If we skip it:** Quitting one odd app closes several.

### Should fix

5. **Menu titles show an underscore: "_File"** (`menubar/items.rs`, `label`) (Tested)
   - **What this is:** Linux apps mark the shortcut letter of a title with `_`.
   - **Problem:** The new bar removes only BarrierKit's own mark, so KCalc's titles read `_File`, `_Edit`. `main` had this right (`dbusmenu_map.rs:57`).
   - **Fix:** Turn `_F` into `F` and `__` into `_` in that one function, with a test.
   - **If we skip it:** It appears as soon as finding 3 is fixed.

6. **The bold title is not the app's name** (`menubar/mod.rs`, `Bar::render`) (Tested)
   - **What this is:** On macOS the first title is always the app's name, in bold, with About, Settings, Hide and Quit.
   - **Problem:** The bar makes the first title bold, whatever it is. BarrierKit apps send an app menu; others do not, so KCalc shows a bold "File" and no name.
   - **Fix:** Add an app menu with the name when the app sends none.
   - **If we skip it:** The bar does not say which app is in front.

7. **Menus can be empty or old when opened** (`bus.rs`, `menus`) (Read)
   - **What this is:** Many apps fill a menu only when told it is about to open.
   - **Problem:** The bar says so once, when the app comes to the front, only for the main titles and never for submenus. It never sends `opened`, which Firefox waits for. A menu that is open does not change either.
   - **Fix:** Send `AboutToShow` and `opened` when a menu or submenu opens, and `closed` after it.
   - **If we skip it:** Recent files, window lists and Undo can be wrong or empty.

8. **Each small change reloads all the menus** (`bus.rs`, `forward`) (Read)
   - **What this is:** Apps send a signal when an item changes, such as Copy turning on.
   - **Problem:** Each signal asks for the whole tree again. Fifty quick signals mean fifty full reloads in a row, and a click waits behind them.
   - **Fix:** Join the signals that are already waiting into one reload.
   - **If we skip it:** Wasted battery, and slow clicks in busy apps.

9. **An app that replaces its menu can lose it** (`malaysia-compositor/src/protocols/appmenu.rs`, `Release`; the same in `main`) (Read)
   - **What this is:** An app ties a menu object to its window.
   - **Problem:** When an old object is released, the address is cleared even if a newer object set it. KCalc does make two objects for one window.
   - **Fix:** Clear the address only if the object released is the one that set it.
   - **If we skip it:** Menus vanish at random in some apps.

10. **Fushi is not started again if it fails too early** (`bus.rs`, `keep_fushi_running`) (Read)
    - **What this is:** The bar starts Fushi and restarts it when it ends.
    - **Problem:** It waits for Fushi's name to disappear. If Fushi crashes before it takes its name, that never happens and there is no second try.
    - **Fix:** When the start fails, wait and try again, each time a little longer.
    - **If we skip it:** With no window in front, the bar can stay empty.

15. **GTK menu items change number while in use** (`main`: `gtkmenus.rs:169`, `:217`, `:625`) (Read)
    - **What this is:** `main` numbers the items of GTK menus itself.
    - **Problem:** It numbers them again on each change. A click that was on its way can run the item next to it.
    - **Fix:** When GTK menus return, send the action's name, not a number.
    - **If we skip it:** The same danger as finding 2.

16. **Apps get the wrong name** (`main`: `menubar/mod.rs:72`) (Read)
    - **What this is:** It finds an app's name and icon from its window.
    - **Problem:** It accepts any text that is part of another. `steam_app_620`, a game, can become the first app that runs `steam`.
    - **Fix:** Match the exact id or `StartupWMClass` only. The new branch matches only the exact id, which is safe but misses some apps.
    - **If we skip it:** Wrong names, and Force Quit shows them.

17. **X11 apps can end with no menu at all** (`main`: `dbusmenu.rs:154`) (Read)
    - **What this is:** Old-style (X11) apps give their menu to the Registrar.
    - **Problem:** `main` stores it and never shows it, while the app may hide its own.
    - **Fix:** When X11 support returns, show those menus or do not offer the Registrar to those apps.
    - **If we skip it:** Nothing today: the new branch has no X11 yet.

18. **The worker has no test** (`bus.rs`; the same in `main`) (Read)
    - **What this is:** The code of findings 1, 2, 7 and 8.
    - **Problem:** Only the conversion of items is tested.
    - **Fix:** One test with a fake app that never answers: the next app's menus must arrive, and the click must reach the right one.
    - **If we skip it:** These bugs come back quietly.

### Nice to have

19. **Icons sent by name are ignored** (`menubar/items.rs`, `icon`) (Read)
    - **What this is:** Apps can send a picture or the name of an icon.
    - **Problem:** Only the picture is read.
    - **Fix:** None for now. macOS 27 hides most menu icons, so leaving them out is closer to it.
    - **If we skip it:** Nothing is lost.

20. **No limit on what an app can send** (`bus.rs`, `top_level`) (Read)
    - **What this is:** The bar accepts a menu of any size.
    - **Problem:** A broken app can send a huge menu and fill the memory of the bar.
    - **Fix:** Stop after a few thousand items.
    - **If we skip it:** Only a very broken app would show it.

17 smaller findings in `main` are left out. They are Reported, and most are in
the Wi-Fi, battery, recent items and Help search code.

## Against macOS

| What macOS does | `main` | New branch |
|---|---|---|
| The bar belongs to the app in front | By window; a modal breaks it | By window; a sheet breaks it (4) |
| A click on the desktop gives the bar to Finder | Own "Desktop" menus, mostly greyed | **Yes, with Fushi** |
| The file manager is restarted if it ends | No such role | **Yes** (see 10) |
| App name in bold, with About, Settings, Hide, Quit | Yes, built for every app | Only if the app sends it (6) |
| Window menu with the open windows and layouts | Yes | Only if the app sends it |
| Help menu with a search field | Yes | No |
| Services | Greyed placeholder | No |
| Recent Items, Force Quit, Sleep, Restart, Log Out, Lock | All but Force Quit | Greyed placeholders |
| Slide from one title to the next with a menu open | Yes | No |
| The open title is highlighted | Yes | No |
| Press, drag and release on an item | No | No |
| Open the bar from the keyboard (Control+F2) | No | No |
| Type to jump to an item | No | Not checked |
| Option changes items while the menu is open | No | **Yes** |
| Menus update while open | Yes | No (7) |
| Status items give way to the app's menus | No handling | No status items |
| The clock has a date and formats, and opens the notifications | Fixed HH:MM; opens them | Fixed HH:MM |
| Height 30, the text follows the wallpaper | Yes | Height yes; the text follows light or dark |
| Hides in full screen, returns at the top edge | Yes | **Yes** |
| A bar on each display | Not checked | One display only |

Sources: Apple's [menu bar guidelines](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar),
[how menus work](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MenuList/Articles/HowMenusWork.html),
[how items are enabled](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MenuList/Articles/EnablingMenuItems.html),
[menu bar settings](https://support.apple.com/guide/mac-help/mchlad96d366/mac),
and a read-only look at this Mac. That the bar stays with an app that has no
windows, and returns to Finder, is known behaviour that Apple does not document.

## What `main` did well

- **One model for both kinds of menu** (`gtkmenus.rs:164`): GTK menus become dbusmenu ones, so the rest exists once.
- **A number on each answer** (`bar.rs:998`): a late answer cannot replace the menus of the app now in front. This is half of the fix for findings 1 and 2.
- **The app's own About, Settings and Quit fill the Mac places** (`remote.rs:118`).
- **Titles remembered per app** (`bar.rs:81`): no flash when changing apps.
- **System services off the drawing thread** (`malaysia-services/src/bus.rs:96`): signals are joined every 150 ms, and a missing service only hides its icon.
- **Sleep waits for the lock screen** (`malaysia-compositor/src/sleep.rs:45`).
- **Power actions do nothing in a test session** (`power.rs:39`).

## What is missing in `the-culling-branch`

In the order suggested. "Again" means rebuild it from the idea; no file is copied.

### A. Make the base right

1. Done: findings 1, 2 and 4, frozen apps, clicks to the right app, dialogs.
2. Done: findings 3, 5 and 6, Registrar, underscores and app name; and 8 and 9.
3. Menus that fill and change while open: finding 7. Fushi that fails early: finding 10.

### B. Menus of the apps

4. App menu for every app: About, Settings, Hide, Hide Others, Show All, Quit. Hide needs minimizing in the compositor first.
5. Window menu: Minimize, Fill, Center, full screen, halves, the list of windows, Bring All to Front. The compositor already has fill, center, halves and full screen. Quarters and pairs are missing there.
6. GTK menus (`gtk_shell1` and `org.gtk.Menus`), for GTK apps that have a menu bar.
7. The ☰ menu of libadwaita apps. `main` needed a patched libadwaita: decide if that is worth it.
8. Help menu with search.
9. "Loading" and "Not Available" rows, and remembered titles.

### C. How it is used

10. Slide between titles, and highlight the open one.
11. Keyboard: open the bar and move between menus. Press, drag and release. `main` had neither.
12. What happens when the titles do not fit. `main` had nothing.

### D. System menu

13. About This Computer.
14. System Settings. It needs the Settings app.
15. Recent Items, with Clear Menu.
16. Sleep, Restart, Shut Down, Log Out, with the dialog; not as in finding 13.
17. Lock Screen. It needs the lock screen.
18. Force Quit. `main` had the window but not the menu item; not as in finding 12.

### E. Right side

19. Clock: opens the notifications, Do Not Disturb with the right button. Date and formats are new work.
20. Icons of other apps (tray), with their menus.
21. Battery, with percentage, time left and Low Power Mode.
22. Wi-Fi: on and off, networks, join.
23. Bluetooth: on and off, devices and their battery.
24. VPN.
25. Printer, while there are jobs.
26. Live Activities and the Focus icon. They need the notifications.
27. Sound, keyboard layout and Control Center: `main` had none of them. README.md plans the keyboard layout.

### F. Look and settings

28. Solid, translucent or floating bar, and text that follows the wallpaper.
29. Height 30 or 38 and large text.
30. Which icons are shown, and the switch for app menus.

### Do not bring back

- **The 57 lists of shortcuts for apps with no menus.** They type keys into the app. On a Spanish keyboard some fail, and a wrong key can destroy work. For those apps, show the name, the window actions and Quit.
- **The "Desktop" menus.** Fushi does that job now, as Finder does.
- **Greyed items that never work**, such as Services.

### Already better than `main`

- Fushi owns the bar when nothing is in front, and is kept running.
- Option changes the items of an open menu.
- Menus keep the app's colours, tags and symbols.
- Less than a tenth of the code.

## Verdict

`main`: good ideas, but do not copy its code for Trash, Force Quit or power.
New branch: a healthy base. Findings 1 to 4, the ones to fix first, are fixed;
7 is next.

## Not checked

- `main` was read, not run.
- macOS with several displays, a notch or a frozen app, and anything that needs an open menu.
- Real Chromium, Electron, Firefox and LibreOffice in the new bar. The only app not from BarrierKit tested with menus was KCalc.
- The 57 lists of shortcuts, beyond a sample of four.
- Accessibility and right-to-left languages.
