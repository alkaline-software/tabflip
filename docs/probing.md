# Probing

How to look at a state of the list or of Settings from a script, without the person's hands, and how to measure what a change costs.

## Rules

- Probe with a copy of its own, never the copy the person is using: `TABFLIP_HOME` at a scratch folder. A copy with its own home ends no other Tabflip at launch (`docs/platform.md`, One Tabflip at a time).
- **A probe copy leaves the Mac alone** (`docs/platform.md`, Rules): it never takes ⌘Tab or a key, acts on no window but those of the apps `TABFLIP_ONLY` names, which are apps made for the trying, opens no link and asks for no permission. Never start a build of ours on the person's Mac without a `TABFLIP_HOME`: it would end their Tabflip and take the shortcut.
- **While the person is at the Mac, `TABFLIP_BEHIND=1`** keeps a copy that plays steps or takes a picture out of their way: the list and Settings past the right edge of the screen farthest right but for a strip a point wide, since a window wholly out of sight is not drawn; no icon in the Dock or the menu bar; the keyboard and the front left where they are. A window goes there clear, and shows once it is past the edge: ordered in, one that is past its screen's edge is brought back whole into it by the system. The copy is of the kind the system never brings to the front (`NSApplicationActivationPolicyProhibited`), and gpui's own calls that put a window on the screen, into the Dock or over the whole screen do nothing in it (`sys::stay_behind`), so a window shows only by way of `sys::out_of_sight`: a new kind of window goes through it, or is never seen. It lets the Mac be whatever else is set, and a window picked in a round (`press:return`) is not brought to the front.
- None of the probes needs a permission: a process may take a picture of its own windows without Screen Recording access, and the list's sample rows need no Accessibility.
- Say what was checked and what was not. A synthetic click does not reach a click handler in a background window, so a picture of the state a click leads to does not show the click works. A key the person presses goes through the tap, which a probe copy without Accessibility does not have.

## A copy

```
cargo build -p tabflip-app
TABFLIP_HOME=<scratch>/home TABFLIP_SHOT=<panel.png> target/debug/tabflip
TABFLIP_HOME=<scratch>/home TABFLIP_SETTINGS=switcher TABFLIP_GO="dark" TABFLIP_SHOT_SETTINGS=<settings.png> target/debug/tabflip
```

| Variable | What it does |
|---|---|
| `TABFLIP_HOME` | the copy's own settings |
| `TABFLIP_SHOT` | the list with sample rows, written to the file once it has come in, then quit |
| `TABFLIP_SHOT_SETTINGS` | Settings, written to the file after the steps, then quit |
| `TABFLIP_BEHIND` | with any of the steps and pictures here (`TABFLIP_GO`, `TABFLIP_LIST`, `TABFLIP_SHOT`, `TABFLIP_SHOT_SETTINGS`, `TABFLIP_DEMO_LOOP`), the copy out of the person's way while they work (above) |
| `TABFLIP_SETTINGS` | the section Settings open on: `general`, `switcher`, `about` |
| `TABFLIP_GO` | steps before the picture, `;` between, a moment apart (`settings::go`) |
| `TABFLIP_APPEARANCE` | `light` or `dark` for the list, in place of the system's |
| `TABFLIP_LANG` | a language's code (`fr`, `de`, `zh-Hans`), in place of the system's |
| `TABFLIP_LIST` | steps for the list with no window open, then quit: `demo` (sample rows, two of them apps with no window), `next`, `asked`, `gone` (the chosen row leaves), `end`; and on the windows of the apps in `TABFLIP_ONLY`, `press:<key>` as the tap tells it (`tab`, `back`, `tab-held` and `back-held` for a key that repeats, `esc`, `return`, `q`, `h`, `w`, `m`), `over:<x>,<y>` (the pointer moved to there in the list's window) and `print` (the rows as they stand) |
| `TABFLIP_ONLY` | the only apps a probe's round sees and acts on, by bundle id, commas between |
| `TABFLIP_ROWS` | how many sample rows |
| `TABFLIP_DEMO_LOOP` | a folder: the list shown and put away four times, as rounds are, two rows down each round, writing `demo0.png`… there |
| `TABFLIP_FRAME_LOG` | each frame of the highlight's slide written to the dev log with its time |

`TABFLIP_GO` and `TABFLIP_LIST` take `wait=<ms>` and `shot=<path>` (a picture there and then) among their steps. `TABFLIP_GO` steps: `dark`, `light`; `pick:language` and `pick:left` (a press on the field of a list); `key:<key>` (`key:down`, `key:escape`); `move:<x>,<y>`, `click:<x>,<y>`, `tap:<x>,<y>` (a press with no frame in it) and `wheel:<x>,<y>,<dy>`, the pointer's own events; `fresh` (the window drawn anew); `size:<w>,<h>` (the window that wide and that tall, as a hand on its edge makes it: with a list open, the list is seen to go where its field goes); `left:<bundle id>` (an app left out); `trouble` (what went wrong said over the page); `language:<code>`; `section:<key>`; `close` and `open` (Settings, as the menu bar's item opens them); `untrusted` and `asked` (Accessibility not given, before and after one Allow); `record` (the shortcut's field waiting for keys); `check` (a check for updates, as the button asks for one, over the network); `unreachable` (a check that could not reach GitHub); `newer` (a newer version found: About's dot and the Update button; nothing is fetched); `downloading`, `installing` and `failed` (what comes of it).

A bug that shows only from the second round on (a resize gpui never heard of) shows in `TABFLIP_DEMO_LOOP` and not in `TABFLIP_SHOT`. With `TABFLIP_FRAME_LOG`, the frames of a slide are 16.7 ms apart on a 60 Hz display.

A round of the real thing, letters and all, is tried on two small apps with windows of their own, opened with `open -g`:

```
TABFLIP_HOME=<scratch>/home TABFLIP_ONLY=test.probe.One TABFLIP_LIST="press:tab;print;press:w;print;press:esc" target/debug/tabflip
```

A picked window comes to the front, so without `TABFLIP_BEHIND` `press:return` is for when nobody is at the Mac.

## A press, a corner, a motion, every language

The studio's checks, with its scripts (the standards' template, `docs/probing.md`, has each in full):

- **A press moves nothing.** `Rscript scripts/press-diff.R <before.png> <after.png>…` prints the box of what differs; it stays inside what was pressed.
- **What a press leaves undrawn.** The pointer's events given to the window (`move:`, `click:`), a picture, `fresh`, and another: the two are the same.
- **A corner.** `Rscript scripts/corners.R <shot.png> <strip.png> <name>=<x>,<y>…` enlarges each eight times.
- **A motion.** Several `shot=` in one run, and `Rscript scripts/film.R <film.png> <x,y,w,h> <frame.png>…` sets them one under another.
- **Every language.** `Rscript scripts/languages.R <sheet.png> <section> [steps]` shoots a section in all eight.

## The guard

`printf '!' | TABFLIP_HOME=<scratch>/home target/debug/tabflip --give-back` says in `<scratch>/home/dev.log` what it would have done: given back for `!` (Tabflip does not answer) and at the pipe's end, nothing after a `.`.

## The windows from a terminal

```
target/debug/tabflip --list
```

prints the windows in the switcher's order, and the apps with none, with their labels, window numbers and full titles. The terminal running it needs Accessibility, or the titles are missing. Debug builds log what each round did and how long its look took to `~/Library/Logs/tabflip-dev.log`, and a probe copy to `dev.log` in its home.

## Measuring

A speed-up starts from a number and ends with another. The stopwatch goes in a copy and comes out when it is done; none is kept. What was found, and what was measured and left, is in `records/optimize.csv` (`docs/optimize.md`).

- **At rest:** `top -pid <pid> -stats cpu,idlew,mem`, with Settings closed and open. Tabflip at rest is at about 0% with a few wakeups a second.
- **A frame:** the time from the top of `render` to a `canvas` laid last in the view's root, which paints after everything else in it. `window.on_next_frame` comes back at the display's next frame, 16.7 ms on a 60 Hz display whatever the frame cost, so it measures the display, not the app. A hover draws the window whole, so whatever `render` calls costs that much at every hover. A frame has about 16 ms.
- **A wait outside a frame:** a timer of 5 ms on the main thread that prints any gap over 30 ms. It finds a slow question to the system that no frame shows.
- **A round:** the dev log's `looked:` line says how many apps were asked and how long the look took; the list shows from the windows last seen while it runs.
- **Not from `--list`** for anything AppKit draws: it runs without an `NSApplication`, and there an app's icon took up to 450 ms that took 0.5 ms in the app (`docs/optimize.md`, Rules).
- **Nothing lost:** what the switcher lists (`--list`) is compared with the old build's, kept beside the new one.
