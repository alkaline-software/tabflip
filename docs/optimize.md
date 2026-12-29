# Optimization

About keeping Tabflip fast and light: the three aims of a pass, how one is done, and the record that makes each pass start where the last one stopped: `records/optimize.csv`, read and written with `scripts/records.R` (the standards' `docs/optimize.md`, The record). What the engine, the toolkit and the shared crates cost is in the standards' own record. Tabflip's hot paths are the press of the shortcut (how soon the list is there), each frame of the list, and what it costs sitting in the menu bar all day.

## Rules

- **A pass has three aims:** the best speed; the least use of the computer (CPU, memory, power, wakeups, disk, network, processes); and nothing the app does lost. The third is never traded for the other two.
- **Measured before and after,** with a stopwatch in a copy or a throwaway test, taken out when done (`docs/probing.md`, Measuring). The numbers go in the record.
- **Incremental.** A pass asks the record for the last one and looks only at what changed since its commit, plus what is `left`. With no row, the pass covers everything.
- **A row's call runs once a row a frame,** and a lookup made at every frame is answered from memory: the app's own writes go into the memory as they go to the disk, and the disk is looked at no more than every half second for another process's write.
- **A path is a name, not a look at the disk.** Whatever the path's root once did to the disk is done once a run. `config::home` asks the disk and other processes once, at its first call, and after that answers in 70 ns.
- **Timed in the app, never in `--list`,** for anything AppKit draws. `--list` runs without an `NSApplication`, and AppKit draws there by slower paths: 14 apps' icons took 560 ms there, one of them 450 ms, against 5 to 8 ms for 15 in the app. A figure from `--list` holds only for the window server's and Accessibility's calls.
- **A frame is timed to a `canvas` painted last,** never to `on_next_frame`, which comes back at the display's next frame, 16.7 ms, whatever the frame cost.
- **A face is asked for by its family's name** (`sys::has_font_family`), never found by listing every installed family, which took 144 ms of every launch.
- **A child process only when its answer is needed.** `pgrep` costs 26 ms; `config::home` runs it only at the launch that has a folder to move.
- **A question to the system is timed as it is met,** once in a turn of the run loop. Asked again at once, AppKit answers from what it keeps for the turn: the running apps read 0.15 ms that way and cost 8 ms at each press.
- **What the person's finger waits for runs at the person's priority.** A thread of one's own starts at the default one, behind every build on the Mac.
- **What a sort goes by is looked up once a row** (`sort_by_cached_key`), or it is looked up at every comparison: the rank of a row reads up to three lists.
- **At rest, nothing wakes.** With Settings closed Tabflip is at 0% with no idle wakeups. A passing note's timers are two one-shot timers set at its first draw, never a clock; the hourly look at whether an update is due is the one timer that repeats.

## A pass

1. `Rscript scripts/records.R optimize`: the last pass's commit and what is left. With none, take everything.
2. List what is new since its commit (`git log <commit>..`, `git diff <commit>`), and the parts of the window it draws.
3. Find the hot paths: what the press does on the main thread (`Controller::begin`, `listed`, `looked`) and how long the look takes (the dev log's `looked:` line); the tap's callback; a frame of the list and of each section of Settings; launch; and at rest, the timers, the display link and the wakeups.
4. Time each suspect, in a copy with `TABFLIP_HOME` at a scratch folder and the probe's variables (`docs/probing.md`), or in a throwaway test for the core and the tap's callback. A copy never quits or signals the person's Tabflip.
5. Fix the cause where every caller goes through.
6. Time it again, the same way.
7. Check nothing is lost: `cargo test -p tabflip-core -p tabflip-app`, and a probe copy of each part changed (`TABFLIP_SHOT`, `TABFLIP_SHOT_SETTINGS`, `TABFLIP_DEMO_LOOP`), in both appearances and in French or German.
8. Write the rows (`Rscript scripts/records.R optimize --add …`), and what was learned as a rule above.
