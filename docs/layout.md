# Layout

Where each part is, a line a file.

```
AGENTS.md         this file
CHANGELOG.md      what each release changed, for the person installing it
docs/             attribution.md, design.md, switcher.md, platform.md, probing.md, optimize.md, release.md
crates/tabflip-core/src/
  shortcut.rs     held modifiers and a Mac key code; config text "cmd-tab"; display "⌘ Tab"
  label.rs        a window title to "Gmail"; twins in one app get a second part
  order.rs        on-screen stacking order, then most recently used
  switcher.rs     the states a round goes through, and the effects asked of the app
  look.rs         the list's size and accent: presets, hex, text on it
  update.rs       the newest published release (GitHub's releases/latest redirect, via curl)
  config.rs       ~/.alkaline/tabflip/config.json (TABFLIP_HOME overrides), moved there from ~/Library/Application Support/tabflip
crates/tabflip-app/src/
  main.rs         start-up, the menus, the probes (TABFLIP_SHOT…), restoring ⌘Tab on exit
  controller.rs   keys in, core effects out, carried out on the Mac; the settings' changes
  panel.rs        the list's window and its drawing
  settings.rs     the Settings window: rail, groups of rows on cards, About, the language's list
  ui.rs           the window's small parts: the pill, key caps, a page coming in, the name's face
  i18n.rs         the window's words in the person's language (locales/words.json)
  licenses.rs     the notices of what the app is made with (assets/licenses.txt), opened from About
  theme.rs        the Settings palette (themes/tabflip.json) with the orchid painted in
  assets.rs       our icons (assets/icons, Tabler) over gpui-component's
  sys/            every macOS call: ax, windows, focus, tap, private (SkyLight), status_item, and placement, languages, login and the Dock in mod.rs
scripts/          dev-app.sh, make-dev-cert.sh, make-icon.sh and icon/, make-readme-gif.sh and readme/, dmg/, release-*.sh, licenses.R and licenses/ (the notices of all that is linked in)
vendor/           gpui-component and block, each with an UPSTREAM.md
```
