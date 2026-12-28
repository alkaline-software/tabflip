# Optimization

About keeping Tabflip fast and light: the three aims of a pass, how one is done, and the log that makes each pass start where the last one stopped. Tabflip's hot paths are the press of the shortcut (how soon the list is there), each frame of the list, and what it costs sitting in the menu bar all day.

## Rules

- **A pass has three aims:** the best speed; the least use of the computer (CPU, memory, power, wakeups, disk, network, processes); and nothing the app does lost. The third is never traded for the other two.
- **Measured before and after,** with a stopwatch in a copy or a throwaway test, taken out when done (`docs/probing.md`, Measuring). The numbers go in the log.
- **Incremental.** A pass reads the log's last entry and looks only at what changed since the commit it names, plus anything it left for later. With no entry, the pass covers everything.
- **A row's call runs once a row a frame,** and a lookup made at every frame is answered from memory: the app's own writes go into the memory as they go to the disk, and the disk is looked at no more than every half second for another process's write.
- **A path is a name, not a look at the disk.** Whatever the path's root once did to the disk is done once a run. `config::home` asks the disk and other processes once, at its first call, and after that answers in 70 ns.
- **Timed in the app, never in `--list`,** for anything AppKit draws. `--list` runs without an `NSApplication`, and AppKit draws there by slower paths: 14 apps' icons took 560 ms there, one of them 450 ms, against 5 to 8 ms for 15 in the app. A figure from `--list` holds only for the window server's and Accessibility's calls.
- **A frame is timed to a `canvas` painted last,** never to `on_next_frame`, which comes back at the display's next frame, 16.7 ms, whatever the frame cost.
- **A face is asked for by its family's name** (`sys::has_font_family`), never found by listing every installed family, which took 144 ms of every launch.
- **A child process only when its answer is needed.** `pgrep` costs 26 ms; `config::home` runs it only at the launch that has a folder to move.
- **A question to the system is timed as it is met,** once in a turn of the run loop. Asked again at once, AppKit answers from what it keeps for the turn: the running apps read 0.15 ms that way and cost 8 ms at each press.
- **What the person's finger waits for runs at the person's priority.** A thread of one's own starts at the default one, behind every build on the Mac.
- **At rest, nothing wakes.** With Settings closed Tabflip is at 0% with no idle wakeups. A passing note's timers are two one-shot timers set at its first draw, never a clock; the hourly look at whether an update is due is the one timer that repeats.

## A pass

1. Read the log's last entry, or with none, take everything.
2. List what is new since its commit (`git log <commit>..`, `git diff <commit>`), and the parts of the window it draws.
3. Find the hot paths: what the press does on the main thread (`Controller::begin`, `listed`, `looked`) and how long the look takes (the dev log's `looked:` line); the tap's callback; a frame of the list and of each section of Settings; launch; and at rest, the timers, the display link and the wakeups.
4. Time each suspect, in a copy with `TABFLIP_HOME` at a scratch folder and the probe's variables (`docs/probing.md`), or in a throwaway test for the core and the tap's callback. A copy never quits or signals the person's Tabflip.
5. Fix the cause where every caller goes through.
6. Time it again, the same way.
7. Check nothing is lost: `cargo test -p tabflip-core -p tabflip-app`, and a probe copy of each part changed (`TABFLIP_SHOT`, `TABFLIP_SHOT_SETTINGS`, `TABFLIP_DEMO_LOOP`), in both appearances and in French or German.
8. Write the log entry: version and date, the commits covered, what was looked at, what was found with numbers before and after, what was left as it is and why, what was left for later.

## Log

Newest first.

### v0.2.6, 2026-12-29: the engine

From the entry below to the commit that adds this one: the engine and the widgets' second frame. With the settings open and untouched, four other apps opening beside it: nothing taken in ten seconds.

The engine: words cut short are looked at once more as they are shaped. Timed for every app at once with the Mac's own fonts and no window (forty names a page, Chinese, Latin and mixed, on one line and on two), a page of new ones, a roll and a width pulled are what they were, but for Chinese on two lines in a face of its own, 0.61 to 0.82 ms a page of twenty; two thirds of those are looked at again as they first come, and a fifth or fewer of the rest. The check for lit plates is a debug build's alone. A large SVG is drawn in pages that go back to the system, and a picture drawn larger than it is has its own color to its edge (`vendor/gpui/UPSTREAM.md`, 35 to 38).

Left for later: nothing.

### v0.2.6, 2026-12-28: round clips and the settings

From the entry below to the commit that adds this one. The list was not timed again: a row of it is drawn as before. With the settings open and untouched: 0.01 s of the processor in ten seconds. A box cuts what it holds to its curves in the engine now (`vendor/gpui`, `scene_mask.rs`), which asks of everything drawn whether it reaches a round corner. Timed in Sekai, three builds turn about (`sekai/docs/optimize.md`): no frame is longer for it.

Left for later: nothing.

### v0.2.6, 2026-12-28: what fades stays

From the entry below to the commit that adds this one: menus, sheets and pages that fade where they stand, a box's edge drawn once, and the shared engine and toolkit. Nothing was found to make faster: each change takes something away from a frame (an offset, a second edge) and adds no call to one.

The engine's part of it (a box's round corners told to what is laid in it, a scroll bar that asks for them, a frame owed when no drawable was had) was timed in Sekai, the build before this work beside this one, turn about: a frame of six kinds of file within 0.03 ms of what it was, the launch the same, nothing taken at rest (`sekai/docs/optimize.md`). The look for what clashes is a debug build's alone.

Left for later: nothing.

### v0.2.6, 2026-12-27

Covered `b4e1ab1..f60bcda` and the commit that adds this entry: gpui 0.3.0 and the toolkit 1.1.0, ⌘Tab given back and its guard, the letters, the apps with no window, the apps to leave out, the menus, the studio's icons and motion. And what the last pass left: a round's look.

Looked at: a round from the press to the first painted frame, part by part; the look; a frame of the list; the picker of apps and what Settings ask at a frame; launch; memory over 340 rounds and 90 openings of Settings, and at rest; the guard; the binary. Measured in dev builds with a stopwatch, on small apps made for it (30 windows) and, for the look, on what ran on the Mac (25 apps, 12 windows), old and new turn about. The Mac was busy with other builds all along (load 9 to 150): each figure is a median, with the 10th and 90th percentile.

| What | Before | After |
|---|---|---|
| The press to the list's first painted frame (33 rounds each) | 155.3 ms (150.1 to 158.6) | 138.5 ms (136.7 to 139.9) |
| The press to the list being told to show, 120 of it the delay | 138.2 ms (135.3 to 141.5) | 122.2 ms (121.3 to 125.3) |
| The main thread held as a round begins (33) | 11.9 ms (10.0 to 14.9) | 0.19 ms (0.18 to 0.21) |
| The press to the round's own look in, which a quick press waits for (33) | 16.6 ms (14.2 to 62.5) | 12.6 ms (11.4 to 19.2) |
| The main thread held as the picker of apps opens | 24 to 28 ms, 93 the first time | none |
| The release's binary | 27.5 MB | 19.9 MB |

- **Which processes are apps was asked on the main thread at every press.** AppKit asks each of the 204 anew once a turn of the run loop: 7 to 8 ms, and the window server's stack 1 to 8 ms more. The list's delay began after both. All of it is off the main thread now (`Controller::look`), the windows of the last look are listed as soon as the stack is in, and the delay counts from the press. The remembered windows are left out of a round where the app in front is new since that look: with no row for it, a quick press stayed where it was, found by trying it (`Controller::remembered`).
- **The look's threads ran at the default priority**, behind the Mac's other work (`windows::waited_for`).
- **Each window was asked four questions**, each a trip to its app; now one (`ax::Element::values`). On the Mac's own apps the list of windows took 3.4 ms (2.8 to 8.6) before and 3.0 ms (2.3 to 15.8) after, within the noise.
- **The names of the apps left out were asked of the system at every frame** of Settings, 0.1 ms an app and 39 ms the first time. They are kept while Settings are open.
- **Two SVG engines were linked in**, ours for the menu's icons beside the one gpui has: 1.9 MB. The rest of what the binary lost is the program linked as one (`lto = "fat"`, one codegen unit), for the same work of the processor (572 s of it, 520 before) on fewer cores.

Left as it is:

- From the list told to show to its first painted frame, 15 ms: the display link starts from rest. The list fades in by the clock, so a frame drawn sooner would be drawn clear.
- A frame of the list, 30 windows: 0.25 ms (0.22 to 0.28). It makes two strings a row in sight; nothing to see in the figure.
- Launch, `main` to the menu bar item: about 140 to 165 ms at this load, 137 in the last pass.
- Memory, the release's build in a bundle: 22 MB at rest and 40 MB once the list has shown. Rounds three a second hold up to 160 MB of the graphics driver's, given back within seconds of rest; after 90 openings of Settings, 34 MB. No idle wakeups, 0.0%.
- The guard: 1.4 MB and no wakeups.

Left for later:

- Most of the binary is the toolkit: gpui's image decoders and the toolkit's editor among it, used or not. It is upstream's.
- A press as the person's finger makes it, through the tap, was not timed: a probe copy has none.

### v0.2.5, 2026-12-09

Covered everything, up to `0d1640f` (the `~/.alkaline/tabflip` folder and the passing notes) and the commit that adds this entry.

Looked at: launch, step by step; `config::home` and `config::path`, the first call and every call after; the tap's callback; what a press does on the main thread (the apps, the window server's stack, the order and the labels, the icons of apps first seen); a frame of the list with 6 and with 60 rows; a frame of each section of Settings; the passing notes' timers; Tabflip at rest. Measured in dev builds (`opt-level` 1, dependencies 2), in probe copies with their own `TABFLIP_HOME`, and in throwaway tests. Five other passes ran on the same Mac at the same time (load average about 13 on 14 cores), so each figure is the median of five runs unless it says otherwise.

Found and fixed:

| What | Before | After |
|---|---|---|
| The wordmark's face found at launch (`ui::find_faces`) | 144 ms | 1.5 ms |
| Launch, `main` to the menu bar item in place | 294 ms | 137 ms |
| The data folder found at launch, neither the old folder nor the new there (`config::home`) | 26 ms | 34 µs |

- **Launch listed every installed font family** to learn whether Optima or Avenir Next is there. Asked for by name (`sys::has_font_family`, as the studio's template does), the same face is found: Optima, checked both ways in the same run.
- **`config::home` ran `pgrep` whenever `~/.alkaline/tabflip` was missing**, to learn whether another Tabflip still used the old folder. A new install has neither folder until its first setting or update check is written, so it paid 26 ms at every launch till then. Now another copy is looked for only when there is an old folder to move; the launch that moves one still pays it, 35 to 43 ms, once.

Left as it is:

- `config::home` after its first call: 70 ns, no disk and no process (`TABFLIP_HOME` read, then a kept path); `config::path` 110 ns. Only loading and saving the settings call them. A launch after the move: 8 µs, one look whether the folder is there.
- The tap's callback, a throwaway test with the system's own key events: 4 ns for a key that passes, 14 ns for the shortcut matched and sent. It takes no lock, and the main thread never waits on it: keys go down an unbounded channel.
- What a press does on the main thread before the round's look: the apps (`windows::apps`) 0.15 ms for 14 apps and the window server's stack (`windows::on_screen`) 0.33 ms, medians of 21 calls; the order 17 to 19 µs and the labels 0.2 to 0.36 ms for 60 windows (a throwaway test), done twice a round. The labels' check for twins compares each row with every other; at 60 windows it is far inside the 120 ms before the list is due.
- App icons, drawn on the main thread when an app is first seen (`Controller::looked`): in the app, 0.4 to 0.8 ms each and 3 ms for the first; 5 to 8 ms for 15 apps at once, the tap's first look; 46 ms once with the system's caches cold. Kept after that, a few µs a look. In `--list` the same calls took 560 ms for 14 apps (Rules, Timed in the app), which looked like a reason to draw them off the main thread and was not.
- A frame of the list, from the top of `render` to a `canvas` painted last, over about 145 frames of `TABFLIP_DEMO_LOOP`, two runs each: 0.19 ms (90th percentile 0.21) with 6 rows, 0.75 ms (0.80) with 60. Put away, the list draws nothing and is not drawn for a change elsewhere.
- A frame of Settings, the same way, over three runs of steps through each section: General 0.51 ms (0.65), Customize 0.44 ms (0.48), About 0.36 ms (0.40).
- The passing notes: each sets two one-shot timers at its first draw, at 6 s and 6.4 s, and nothing after. A note drawn and its window closed: in `top`'s two-second samples over 20 s, 0.0% CPU, no idle wakeups and 65 MB; with Settings open on About once the note had passed, 0.0% and no idle wakeups too.
- The rest of launch: gpui and gpui-component starting, about 95 ms from `main`; the list's window opened, 27 to 38 ms; the menu bar item, 13 ms, of which its five lines' icons drawn by resvg are 6.5 ms. Each is the toolkit's or done once.

Left for later:

- A round's look was not timed: the terminal this pass ran from had no Accessibility, so a probe copy had no tap and `--list` no titles. `docs/switcher.md` says 3 to 35 ms; the next pass times it from a terminal with Accessibility, by the dev log's `looked:` line.
- If an app's icon is found slow in the app itself, it moves off the main thread: drawn on the background executor, the row taking it when it comes.
