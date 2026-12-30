# Layout

Where each part is, a line a file.

```
AGENTS.md         this file
CHANGELOG.md      what each release changed, for the person installing it
docs/             attribution.md, design.md, switcher.md, platform.md, probing.md, optimize.md, release.md
records/          what every optimization pass timed, looked at and left, a row a thing (optimize.csv), read and written with scripts/records.R
crates/tabflip-core/src/
  keys.rs         what becomes of a key: kept or passed, and what the switcher is told; the letters
  shortcut.rs     held modifiers and a Mac key code; config text "cmd-tab"; display "⌘ Tab"
  label.rs        a window title to "Gmail"; twins in one app get a second part
  order.rs        which row comes first: the windows by when they were last used, then the stack, then those put away and the apps with no window; the places kept while the list is up
  pointer.rs      when the pointer over the list counts
  switcher.rs     the states a round goes through, and the effects asked of the app
  look.rs         the list's size and accent: presets, hex, text on it
  update.rs       the newest published release (GitHub's releases/latest redirect, via curl)
  config.rs       ~/.alkaline/tabflip/config.json (TABFLIP_HOME overrides), moved there from ~/Library/Application Support/tabflip
crates/tabflip-app/src/
  main.rs         start-up, the menus, the probes (TABFLIP_SHOT…), restoring ⌘Tab on exit
  controller.rs   keys in, core effects out, carried out on the Mac; the settings' changes
  panel.rs        the list's window and its drawing
  settings.rs     the Settings window, on the crate settings-panel: rail, General, Switcher, About, the fields that drop a list; the probe's steps
  menu.rs         the list a field drops, with the keyboard along it
  widgets.rs      the studio's shared drawing: lights and clocks, the pill, the switch, the segmented control, key caps, a page coming in, the name's face
  scroll.rs       the studio's router of the wheel, a gesture staying in the scroller it began in
  i18n.rs         the window's words in the person's language (locales/words.json)
  licenses.rs     the notices of what the app is made with (assets/licenses.txt), opened from About
  theme.rs        the Settings palette (themes/tabflip.json) with the orchid painted in
  assets.rs       where a picture is found: assets/, the studio's icons, the toolkit's
  sys/            every macOS call: switcher (the system's ⌘Tab taken and given back, and its guard), tap, keyboard (where the letters are), ax, windows, focus, act (the letters), private (SkyLight), status_item, and placement, languages, login and the Dock in mod.rs
crates/icons/     the studio's icons, the same crate in every product (`crates/icons` of the standards' template)
crates/settings-panel/  what the settings are built from, the same crate in every product: the sizes, a group, a row, a list's field, the plan of the sections
scripts/          dev-app.sh, make-dev-cert.sh, make-icon.sh and icon/, make-readme-gif.sh and readme/, dmg/, release-*.sh, vm-clean.R (the virtual machines emptied after a release), licenses.R and licenses/ (the notices of all that is linked in), languages.R, press-diff.R, corners.R and film.R (a probe's pictures checked), records.R (records/)
vendor/           gpui, gpui-component and block, each with an UPSTREAM.md
```
