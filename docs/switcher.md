# Switcher

About `crates/tabflip-core/` (`shortcut.rs`, `keys.rs`, `label.rs`, `order.rs`, `pointer.rs`, `switcher.rs`, `look.rs`, `config.rs`, `update.rs`) and `crates/tabflip-app/src/controller.rs`: what a round of the switcher is, which window comes first, what a row says, and where each piece runs.

## Rules

- **The core decides, the app carries out.** Every rule about which window comes first, what a row says and what a key does is a pure function or a state machine in `tabflip-core`, with tests. The app reads the Mac, hands the core plain data, and does the `Effect` it gets back. A change of behavior starts as a core test.
- **The list never waits for a look, and a pick always does.** A round lists the windows last looked at as soon as the window server says which are on screen, a millisecond or two on, those still there or put away (`Switcher::remembered`; not where the app in front was opened since, which has no row there to count the steps from), and replaces them when its own look comes back from the background executor (`Switcher::listed`). An app slow to answer never keeps the list from showing. A pick made before the round's own look is in waits for it: a window opened since the last look is missing from the remembered ones, and a quick press would go to the wrong window.
- **The windows are looked at only when a round begins.** A look asks every app for its windows, and each app must answer, so it is not taken at every app switch. A round's own look takes 11 to 19 ms, longer where an app is slow, in before the list is due (120 ms from the press itself) and before a quick press is let go (about 80 ms).
- **The window selected stays selected** when a fresh look replaces the rows, once the list has shown (`Switcher::keep`). Before that nobody has chosen a window, only how many down to go, and the count is from the window in front now: with a window opened since the last look, a quick press went two back.
- **What an app did not answer is not an answer.** An app that hangs, or whose window is on its way into the Dock, answers no question for a while; it has the windows it had (`windows::list`, `Controller::looked`). Taken for one with none, its rows went and came back.
- **Settings are read at launch and written on each change** (`Config::save`), and a write that fails says so in Settings. They are read value by value (`config::read_as`): one this version cannot take is left at its default by itself, and every other choice stays. The folder is `~/.alkaline/tabflip`, the studio's folder with one for each of its apps; `TABFLIP_HOME` moves it, for tests and probes.
- **The folder from before, `~/Library/Application Support/tabflip`, is moved to `~/.alkaline/tabflip` whole at the first launch** (`config::settle`): a rename, never a copy, and only while the new folder is not there. A move that fails leaves the folder where it was and Tabflip uses it there, so nothing goes missing. Nothing in the config names a path, and the login item is the system's (`SMAppService`), so nothing else points into the folder.

## A round

1. **The shortcut's key is pressed** with its modifiers held. The tap swallows it and sends `Key::Trigger`; the switcher begins a round (`Effect::Begin`) with a number of its own.
2. **The windows are listed**: the remembered ones at once, then the round's own look (`Controller::look`: the apps, the stack, each app's windows, the window in front). Each answer is tagged with its round, and one from an older round is dropped. The list's window goes on screen, clear, at the same moment (`Panel::ready`, `docs/platform.md`, The list's window).
3. **The list shows** once both the appear delay (120 ms by default, `appear_delay_ms`) has passed and the windows are in (`Effect::Show`). A quick press and release picks before the delay, and the list never shows.
4. **Tab, ⇧Tab, the arrows and the pointer** move the selection (`Effect::Redraw`), and the letters act on it (The letters). Steps taken before the windows are in are counted from the first window and kept.
   - **A press goes round, and a held key stops at the end** (`Switcher::step`, decided December 29, 2026): Tab held goes down to the last row, ⇧Tab and ↑ held up to the first, and there they wait. The end is a place the hand can let go on without looking, and the next press goes round from it. A key still down as the list closes is kept from the app until it is let go (`Keys::kept`), or its repeats were typed into the window just picked; it opens no new round.
   - **The pointer counts once it has gone 8 points** from where it was as the list came up (`Pointer`, decided December 29, 2026). The list opens in the middle of the screen, often under the pointer, and a nudge of the mouse chose the row there, so letting go went to the wrong window. A key gives the say back to the keys, until the pointer has gone as far again. A click picks its row at once.
5. **Letting go of the modifiers, or Return,** picks the selected window (`Effect::Focus`): it is noted as just used and brought to the front off the main thread (`docs/platform.md`, Focus). A click on a row picks that row. Escape closes with nothing changed.

Between rounds, each time another app comes forward, only that app is asked which window has the keyboard, off the main thread, and the window is noted as just used (`Controller::app_activated`). It is watched while it is in front (`Controller::watch_front`, `ax::Watch::focus`): it says when another of its windows takes the keyboard, by a click or its own ⌘`, and is asked again then. The remembered windows are the last round's look, or the one taken when the tap starts (`Controller::refresh`).

## The letters

While the list is up, Q, H, W and M do to the chosen row what they do with ⌘ in an app (`keys::Act`): the app is asked to quit, and asks what it always asks; it is hidden, or shown again; the window is closed by its own close button; it is minimized, or brought back. The rules, each a core test:

- **They act on what is seen.** Before the list has shown they do nothing.
- **Once a press.** A key held down repeats, and Q held would quit one app after another. With ⇧, or a modifier the shortcut has not, they do nothing; where the shortcut is not held by ⌘, ⌘ may be pressed beside it.
- **The list stays up, and its rows in their places** (`order::steady`). The app says when a window or itself is gone (`ax::Watch`, `sys::changes`), and the list is looked at again then. The row after the one that went is chosen.
- **Letting go after one brings nothing forward** until the choice has moved: a window just minimized would come straight back, and one closed would send the person to whatever took its row.
- **By the letter and not its place.** Q is where a US keyboard has A on a French one, so the keys are found by what each types with ⌘ held (`sys::keyboard`), at launch and as the system says another keyboard is chosen.
- An app with no window has none to close or minimize, and the Finder is not quit, as the system's ⌘Tab does not quit it.

## Which row comes first

`order::order`, by when each window was last used (decided December 29, 2026):

1. the window the person is in: of the app in front, the one with the keyboard, or its top one where that is no row (a dialog's, a palette's);
2. the windows on screen that were used, the latest first (`Uses`, the last 256);
3. those on screen never used since Tabflip opened, as the system stacks them, front to back;
4. those put away (minimized, or their app hidden), the latest used first, and then any the system has no number for;
5. the apps that have no window here, the latest used first.

A window an app lists twice is one row. The order went by the stack alone before, and a press on an app in the Dock, which brings up all of its windows, put them over the window used just before: a quick press then went to another window of the same app.

- **Used is having had the keyboard**, by the app's own word. A window that gives way to another of its app within 400 ms was passed and not used: a press on one window of an app brings the app forward with the window it had last for a moment (`Uses::seen`).
- **What was picked in the list is used at once**, and for 300 ms stands against what an app or the system still says (`Uses::pick`, `Uses::front`), so two quick presses one after the other go there and back.
- **A quick press opens nothing that was put away** while there is a window in sight. With the only window of the app in front minimized, the person is nowhere in the list, and a press goes to the first row, the window used before it (`Switcher::enter`).
- **An app with no window here** is a row of its own (`Window::alone`), as the system's ⌘Tab has it: one whose windows are all closed, or on another desktop, which picking it goes to. The one in front comes first of all, since it is where the person is. One whose window was used and is on another desktop, or in a full screen, stands where that window was used, among the windows (`private::on_a_desktop` says which are; one closed is on none), so a quick press from a full screen goes back to the desktop it was entered from.
- **An app left out** in Settings (`Config::left_out`, by its bundle id) is not asked for its windows and has no row. With it in front, the first row is already somewhere else, and a press goes there (`Switcher::enter`).
- **Tabflip's own Settings** are a row while they are open (`settings::as_row`): an app asks every other of its windows and never itself, and they could not be found from the list.

## What a row says

`label::short_label` cuts a title at ` - `, ` — `, ` – `, ` | `, ` · `, ` • ` after removing unread counts and unsaved marks, and drops the app's own name and anything after it (Chrome's profile). Apps in `LAST` (browsers, VS Code-family editors) take the last part, others the first. Two windows of one app that would read the same get a second part each (`labels`). A new app that reads wrong gets a test in `label.rs` and, if needed, an entry in `LAST`.

## The shortcut

What becomes of a key is `keys::Keys::answer`: kept from the app in front or not, and what the switcher is told. The tap asks it of every key and does what it says.

`Shortcut` is the held modifiers and a Mac key code (US layout positions, the numbers the tap reads), kept in the config as text (`cmd-tab`) and shown as `⌘ Tab`. ⇧ with the key moves up; ` with the shortcut's modifiers moves up too, since ⌘` is already in the hand. A shortcut with no ⌘, ⌥ or ⌃, with ⇧ held, or on one of the switcher's own keys (Esc, Return, the arrows) is refused with the reason (`Invalid`), which Settings shows under the field.

## The look

`look.rs` holds the list's size (Small, Medium, Large, a scale on every measure: 1, 1.25, 1.5) and the list's accent (`highlight` in the code and the config): the studio's seven colors by name (orchid first), each with a light and a dark value, or a hex color of the person's own, with `dark_text_on` deciding when text on it turns dark.

## The update

`update.rs` asks GitHub's `releases/latest` redirect for the newest published tag through `curl` (the app carries no HTTPS client), fetches that release's disk image under its stable name, and swaps the bundle in place (`docs/release.md`, The pieces a release carries). A check runs off the main thread at a press, and once a day while Check automatically is on: at launch, and as an app comes forward, which happens many times a day and needs no clock (`Controller::app_activated`). One that failed is tried again an hour on. A newer version found is kept in the config (`latest`), so it is on About's button, the rail's dot and the menu bar's menu at the next launch too.
