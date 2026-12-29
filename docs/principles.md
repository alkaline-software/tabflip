# Principles

What the product stands on, the bar every change meets, and the rules that hold in every session, each with why. `AGENTS.md` names them in a line each; this is where they are whole.

## The person first

A person opens a page, presses a button, scrolls, closes a window, and each time they expect something. The product does what they expect. This comes ahead of how a thing looks and of what is easy to build, and a rule here that gives people something they did not expect is mended. It is a standard of judgment, with no number to check it by, so of everything that opens, answers a press or follows a gesture, ask:

- **What did they come to do?** It is in front of them at once, at a size they can read, with nothing to set first.
- **How is this kind of thing used?** A document is read down its lines and opens at a comfortable width; a table is larger than any window and opens at 100%. Each kind gets the behavior its use asks for.
- **What will they want the next time?** What was done for a moment (a zoom, a find, a selection) ends with it. How they like to work (a language, an accent, a list or a grid) is kept.
- **What does their hand already know?** A key, a gesture and a press do what the system and the apps used every day have taught.
- **What stands in their way?** A step, a question, a setting, a movement they did not ask for: taken out, or there for a reason that serves them.
- **Would it have to be explained?** Then it is drawn again until it need not be.

Before building, the expectation is written in one sentence ("Someone who opens a table expects…"), and the result is tried as that person, from opening to closing and opening again. A fault someone reports is an expectation that was broken: name it, and look for every other place that breaks it.

## The standard

Tabflip is an Alkaline Software product, held to the studio's standard: minimal, calm, intuitive, finished in every state. `docs/design.md` is that standard in Tabflip's own terms (its orchid accent, its icon, its window, its list, the menu bar item, motion, languages), and every change a person can see meets it unasked. Read it before touching anything a person sees. Three of its rules hold in every session:

- **Nothing jumps.** What appears, goes, opens, closes, grows or moves does so over a moment, with the pattern its neighbors use.
- **Every word a person sees goes through `i18n::t`** (or `tf`) and is in `locales/words.json` in every language; `cargo test -p tabflip-app` fails otherwise.
- **Look before saying it is done**: at all the change shows, hides or moves, in both appearances, in English and in French or German (`docs/probing.md`).

## Rules that hold everywhere

- **The system's ⌘Tab is always given back**: on at launch before anything can fail, at quit, on a signal and in the panic hook, by a guard process whatever else ends Tabflip, and as Accessibility is taken away or the app hangs (`docs/platform.md`).
- **One Tabflip runs at a time**; a probe copy with its own `TABFLIP_HOME` ends none, and leaves ⌘Tab, the keyboard and the person's windows alone (`docs/platform.md`).
- **The key tap runs on a thread of its own, and its callback only matches and forwards** (`docs/platform.md`).
- **The main thread never waits on another app**: every Accessibility question runs on the background executor, each with a 0.25 s timeout (`docs/platform.md`).
- **Nothing slow is asked while a frame is built**: what the system has is found once, at launch (`docs/design.md`, Frames).
- **Accessibility is the one permission**: never read `kCGWindowName` (`docs/platform.md`).
- **Whether Accessibility is given is whether the tap can be made**, never `AXIsProcessTrusted` alone, and Allow first forgets the system's old entry (`docs/platform.md`, Accessibility).
- **Private calls are looked up by name** (`sys/private.rs`), so a macOS without one loses a feature, not the app (`docs/platform.md`).
- **The list never waits for a look**: the windows last seen show at once and a fresh look replaces them (`docs/switcher.md`).
- **The panel window is opened once and put away with `orderOut`** after a clear frame (`docs/platform.md`, The list's window).
- **Settings close by `on_window_closed`**, never `on_window_should_close`, which ⌘W never asks (`docs/platform.md`).
- **One copy of gpui.** It is 0.3.0 from crates.io, with what the studio changed in `vendor/gpui/` patched in by the root's `[patch.crates-io]`; every manifest says `gpui = "0.3.0"`, and another version or a git source makes a second copy nothing is built against. Changes go in `vendor/gpui/` or `vendor/gpui-component/`, marked `(Studio addition.)`, listed in the folder's `UPSTREAM.md` and taken back to the standards, whose copies these are, byte for byte. Rust is the version in `rust-toolchain.toml`. Build from the root, never inside `vendor/`. (`AGENTS.md`, Dependencies)
- **Other apps are asked only when a round begins** or a letter was pressed on the list, and nothing runs at rest; between rounds the app in front alone is heard, as it comes forward and as it says another of its windows has the keyboard (`docs/platform.md`).
