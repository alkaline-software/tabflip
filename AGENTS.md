# AGENTS.md

## What this is

**Tabflip** is a macOS window switcher (Rust and GPUI, `crates/`). Hold the shortcut (⌘Tab by default) and a vertical list of every window shows, each row an app icon, a word or two for the window, and the app's name. Let go and that exact window comes to the front. That is all it does. It is a stand-alone app with no code or runtime tie to any other project.

The one idea: **the core decides, the app carries out.** Every rule about which window comes first, what a row says and what a key does is a pure function or a state machine in `tabflip-core`, with tests. The app reads the Mac, hands the core plain data, and does the `Effect` it gets back, so the behavior is tested without a Mac and a change of behavior starts as a core test (`docs/switcher.md`).

This file is the map: what the product is, the rules in a line each, and which doc to read before touching what. The detail is in `docs/`, each rule's whole story in `docs/principles.md`.

## The standard

Tabflip is an Alkaline Software product, held to the studio's standard:

- Nothing jumps.
- Every word a person sees goes through `i18n::t` (or `tf`) and is in `locales/words.json` in every language; `cargo test -p tabflip-app` fails otherwise.
- Look before saying it is done: at all the change shows, hides or moves, in both appearances, in English and in French or German (`docs/probing.md`).

(`docs/principles.md`, The standard, has each in full.)

## Rules that hold everywhere

- **The person first.** Someone opens, presses, scrolls or closes a thing expecting something, and the product does that. Before building, write the expectation in one sentence; what was done for a moment (a zoom, a find) is not remembered; a fault reported is an expectation broken, looked for everywhere. (`docs/principles.md`, The person first)
- The system's ⌘Tab is always given back: at launch, at quit, on a signal, in the panic hook, by a guard process whatever else ends Tabflip, and as Accessibility goes or the app hangs (`docs/platform.md`).
- One Tabflip runs at a time; a probe copy with its own `TABFLIP_HOME` ends none, and leaves ⌘Tab, the keyboard and the person's windows alone (`docs/platform.md`).
- The key tap runs on a thread of its own, and its callback only matches and forwards (`docs/platform.md`).
- The main thread never waits on another app: every Accessibility question runs on the background executor, each with a 0.25 s timeout (`docs/platform.md`).
- Nothing slow is asked while a frame is built: what the system has is found once, at launch (`docs/design.md`, Frames).
- Accessibility is the one permission: never read `kCGWindowName` (`docs/platform.md`).
- Whether Accessibility is given is whether the tap can be made, never `AXIsProcessTrusted` alone, and Allow first forgets the system's old entry (`docs/platform.md`, Accessibility).
- Private calls are looked up by name (`sys/private.rs`), so a macOS without one loses a feature, not the app (`docs/platform.md`).
- The list never waits for a look: the windows last seen show at once and a fresh look replaces them (`docs/switcher.md`).
- The panel window is opened once and put away with `orderOut` after a clear frame (`docs/platform.md`, The list's window).
- Settings close by `on_window_closed`, never `on_window_should_close`, which ⌘W never asks (`docs/platform.md`).
- One copy of gpui: 0.3.0 from crates.io, with `vendor/gpui/` patched in.
- Other apps are asked only when a round begins or a letter was pressed on the list, between rounds the app in front alone is heard, and nothing runs at rest (`docs/platform.md`).

(`docs/principles.md`, Rules that hold everywhere, has each in full.)

## Beginning and ending a piece of work

Work on the app begins on a new branch named for the version it will be, and ends on `main` once that version is out. The steps are the same in every product of the studio's: `docs/git.md` in the standards (`../standards/docs/git.md` where that repository is beside this one, else https://github.com/alkaline-software/standards/blob/main/docs/git.md). Read it before the first git command. In short:

- Where the person has not said whether they want a plan or the work begun, ask. A plan makes no branch.
- To begin: nothing uncommitted or unpushed is left on the branch at hand, `main` is switched to and level with GitHub (`git pull --ff-only`), and a new branch from it is pushed, `vX.Y.Z-<what it is about>`, one word or two in kebab case. A small version (小版本) adds one to the last number; a big one (大版本) adds one to the middle number and sets the last to 0.
- To end, after the release (`docs/release.md`, its last step): the branch is committed and pushed, merged into `main`, and `main` is switched to.

## Before you edit, read

| Touching | Read first |
|---|---|
| Anything a person sees: a row, a control, a color, the list, Settings, the icon, the menu bar item, motion, a language | `docs/design.md` |
| The shortcut, the order, the labels, a round of the switcher, the config, the update (`tabflip-core`, `controller.rs`) | `docs/switcher.md` |
| A call to macOS: the tap, Accessibility, the window list, focus, SkyLight, the panel's window, the menu bar and the Dock, login, languages, the dev build's signing (`sys/`) | `docs/platform.md` |
| Looking at a state from a script, measuring a speed | `docs/probing.md` |
| Making something faster or lighter | `docs/optimize.md` |
| A release, a script under `scripts/release-*`, CI | `docs/release.md` |
| Where a file is, what a script does | `docs/layout.md` |
| Running the dev build, relaunching, cleaning up after a release | `docs/running.md` |

A subagent handed work on a file is told to read its doc too.

## Layout

The tree of the repository, a line a file: `docs/layout.md`.

## Running it

`docs/running.md` has the whole of it. In short:

- `scripts/dev-app.sh` builds and opens the dev app, quitting any running copy first; `target/debug/tabflip --list` shows the windows as the switcher sees them.
- One dev build at a time, signed so Accessibility survives a rebuild (`docs/platform.md`).
- A release ends with `scripts/release-clean.sh` (`docs/release.md`).

## Writing things down

- A fact goes where its code is: how a part works and its traps in that part's doc, under `## Rules` when breaking it loses data or brings back a bug. This file gets a line only for a rule every session follows, or a row in its table. That line is one sentence and the doc to read; the story goes in the doc (`docs/principles.md` for the rules). Codex reads at most 32 KB of instruction files and Claude Code reads this one at every session, so it stays short.
- What is so now and why, not how it got there. An approach tried and dropped gets one sentence, only where someone might try it again.
- No hard wraps: a paragraph or a list item is one line. American spelling. No em dashes. Name the place, not a line number (`docs/design.md`, Motion; `widgets::wordmark`).
- A lesson learned goes in these docs, never in an agent's private memory.
- The changelog is written for the person installing the app (`docs/release.md`, step 2).

## Testing

```
cargo test -p tabflip-core -p tabflip-app
```

The core's tests need no Mac and no window. The app's test holds the languages' table to the phrases the code asks for. No test reads or writes the person's settings: the config's tests parse text, and every probe gives itself a `TABFLIP_HOME`.

## Dependencies

`crates/icons` is the studio's, the same byte for byte in every product, and so are `crates/settings-panel`, `vendor/` and what `widgets.rs` and `scroll.rs` take from the standards' template: a change goes back there (`Rscript scripts/shared.R ../tabflip`, run in `standards`, says where a copy differs).

gpui is 0.3.0 from crates.io, with what the studio changed in `vendor/gpui/` patched in by the root `Cargo.toml` (its `UPSTREAM.md`). Another version, or a git source, makes a second gpui that gpui-component will not build against. gpui-component is pinned by `rev` in the app's manifest and built from `vendor/gpui-component/`, the studio's copy of that revision, through `[patch]` in the root `Cargo.toml`, so the manifest still names where the code came from. Each change made to it is marked `(Studio addition.)` in the source and numbered in its `UPSTREAM.md`, or it is lost at the next move to a newer upstream. The vendored crates are workspaces of their own: cargo run inside `vendor/` resolves another lock and writes a second `target/`.
