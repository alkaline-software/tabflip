//! Tabflip: switch between windows, not apps.
//!
//! A menu bar app: an item in the menu bar and no Dock icon, except
//! while Settings are open. Hold the shortcut (⌘Tab by default) and a list
//! of every window shows; let go and the selected one comes to the front.
//! `tabflip --list` prints the windows as the switcher would show them.

mod assets;
mod controller;
mod i18n;
mod licenses;
mod menu;
mod panel;
#[allow(dead_code)] // zooming and what scrolls by itself, for a product that has them
mod scroll;
mod settings;
mod sys;
mod theme;
mod widgets;

use gpui::*;
use gpui_component::input;
use tabflip_core::update;

actions!(tabflip, [Quit, Hide, HideOthers, ShowAll, CloseWindow, Minimize, Zoom, OpenSettings, About, CheckUpdates, ReleaseNotes, ReportProblem, Escape]);

/// The app's menus at the screen's top, there while Settings are open and
/// Tabflip is in the Dock: the Mac's own choices for an app, in the
/// language in use.
fn app_menus() -> Vec<Menu> {
    let t = i18n::t;
    let menu = |name: &'static str, items: Vec<MenuItem>| Menu { name: name.into(), disabled: false, items };
    vec![
        menu(
            "Tabflip",
            vec![
                MenuItem::action(t("About Tabflip"), About),
                MenuItem::action(t("Check for Updates…"), CheckUpdates),
                MenuItem::separator(),
                MenuItem::action(t("Settings…"), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(t("Hide Tabflip"), Hide),
                MenuItem::action(t("Hide Others"), HideOthers),
                MenuItem::action(t("Show All"), ShowAll),
                MenuItem::separator(),
                MenuItem::action(t("Quit Tabflip"), Quit),
            ],
        ),
        menu(
            t("Edit"),
            vec![
                MenuItem::os_action(t("Undo"), input::Undo, OsAction::Undo),
                MenuItem::os_action(t("Redo"), input::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action(t("Cut"), input::Cut, OsAction::Cut),
                MenuItem::os_action(t("Copy"), input::Copy, OsAction::Copy),
                MenuItem::os_action(t("Paste"), input::Paste, OsAction::Paste),
                MenuItem::os_action(t("Select All"), input::SelectAll, OsAction::SelectAll),
            ],
        ),
        menu(t("Window"), vec![MenuItem::action(t("Minimize"), Minimize), MenuItem::action(t("Zoom"), Zoom), MenuItem::separator(), MenuItem::action(t("Close Window"), CloseWindow)]),
        menu(t("Help"), vec![MenuItem::action(t("Release Notes"), ReleaseNotes), MenuItem::action(t("Report a Problem…"), ReportProblem)]),
    ]
}

/// The menus put in place, and two of them named to the system, which lists
/// the open windows in the one and searches every menu from the other.
pub fn set_menus(cx: &mut App) {
    cx.set_menus(app_menus());
    sys::name_window_menu(i18n::t("Window"));
    sys::name_help_menu(i18n::t("Help"));
}

/// The menu bar item's menu: each section of Settings with the rail's
/// icon, the updates beside About, which name a newer version while one
/// waits, and Quit under a line of its own.
pub fn menu_lines(newer: Option<&str>) -> Vec<sys::status_item::MenuLine> {
    let line = |key, title: String, path: &str, keys, gap| sys::status_item::MenuLine { key, title, icon: assets::Assets.load(path).ok().flatten().map(|b| b.into_owned()).unwrap_or_default(), keys, gap };
    let mut lines: Vec<_> = settings::SECTIONS.iter().map(|&(key, title, path)| line(key, i18n::t(title).into(), path, "", key == "about")).collect();
    lines.push(match newer {
        Some(v) => line("updates", i18n::tf("Update to {v}…", &[("v", &v)]), "icons/download.svg", "", false),
        None => line("updates", i18n::t("Check for Updates…").into(), "icons/refresh.svg", "", false),
    });
    lines.push(line("quit", i18n::t("Quit Tabflip").into(), "icons/logout.svg", "q", true));
    lines
}

/// Settings on the updates: a newer version that waits is on its button there, and with none known one is looked for.
fn show_updates(cx: &mut App) {
    settings::show(Some("about"), cx);
    let c = controller::get(cx);
    if c.read(cx).update.available.is_none() {
        c.update(cx, |c, cx| c.check_updates(false, cx));
    }
}

/// What a menu's choice does to the window in front.
fn with_window(cx: &mut App, f: impl FnOnce(&mut Window) + 'static) {
    let Some(w) = cx.active_window() else { return };
    cx.defer(move |cx| {
        let _ = w.update(cx, |_, window, _| f(window));
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first() {
        // The guard of the system's ⌘Tab, a copy of this binary
        // (`sys::switcher`).
        if first == sys::switcher::GUARD {
            sys::switcher::is_the_persons();
            return sys::switcher::guard();
        }
        sys::ax::limit_waits();
        if first == "--list" {
            return list();
        }
        // `tabflip --try-update <bundle>`: the newest release's disk image
        // fetched and swapped into that bundle, a throwaway copy, with
        // nothing opened: the update's steps short of the relaunch.
        if let (true, Some(bundle)) = (first == "--try-update", args.get(1)) {
            return try_update(std::path::Path::new(bundle));
        }
    }
    // The system's ⌘Tab is put back on before anything else: a Tabflip
    // that was killed with it off, and its guard with it, leaves it off. A
    // probe copy and the words above leave it alone, since the person's own
    // Tabflip may have it.
    sys::switcher::is_the_persons();
    sys::switcher::give_back();
    sys::switcher::restore_on_exit();
    sys::ax::limit_waits();
    sys::log(format_args!("start: {}, Accessibility {}", std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(), sys::ax::trusted()));
    // A run a script drives leaves the person's clipboard alone.
    if sys::switcher::lets_be() {
        // SAFETY: nothing else has been started that reads the environment.
        unsafe { std::env::set_var("GPUI_OWN_PASTEBOARD", "1") };
    }

    let mut app = gpui_platform::application().with_assets(assets::Assets);
    if sys::behind() {
        // Not in the Dock for a moment either, as gpui starts.
        app = app.with_windowing(WindowingRequest::Headless);
    }
    // Opened again from Finder or Spotlight while running: Settings, which
    // is the way back to them with the menu bar item hidden.
    app.on_reopen(|cx| {
        if cx.try_global::<controller::Global_>().is_some() {
            settings::show(None, cx);
        }
    });
    app.run(|cx: &mut App| {
        gpui_component::init(cx);
        gpui_component::tooltip::set_label(|text, window, cx| widgets::tip(text, window, cx));
        sys::hover_only_in_sight();
        i18n::set(&i18n::chosen());
        sys::stay_in_menu_bar();
        sys::stay_behind();
        // One Tabflip at a time, the one opened last: two would each take
        // the shortcut. A probe copy, with a home of its own, leaves the
        // others be.
        let ended_others = !sys::switcher::lets_be() && sys::end_other_tabflips();
        theme::install(cx);
        widgets::find_faces(cx);
        let controller = cx.new(|_| controller::Controller::new());
        cx.set_global(controller::Global_(controller.clone()));
        if ended_others {
            // A copy that quits gives the system its ⌘Tab back, after this
            // one may have taken it: taken again once they are gone.
            let c = controller.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(3500)).await;
                let _ = c.update(cx, |c, _| {
                    if c.listening {
                        c.apply_shortcut();
                    }
                });
            })
            .detach();
        }
        panel::install(cx);
        settings::watch_close(cx);

        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &Hide, cx| cx.hide());
        // The other apps are not for a copy out of the person's way to touch.
        if !sys::behind() {
            cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
            cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
        }
        cx.on_action(|_: &OpenSettings, cx| settings::show(None, cx));
        cx.on_action(|_: &CloseWindow, cx| settings::close(cx));
        cx.on_action(|_: &Minimize, cx| with_window(cx, |w| w.minimize_window()));
        cx.on_action(|_: &Zoom, cx| with_window(cx, |w| w.zoom_window()));
        cx.on_action(|_: &About, cx| settings::show(Some("about"), cx));
        cx.on_action(|_: &CheckUpdates, cx| show_updates(cx));
        cx.on_action(|_: &ReleaseNotes, cx| controller::get(cx).update(cx, |c, cx| c.open(&update::release_page(update::current_version()), cx)));
        cx.on_action(|_: &ReportProblem, cx| controller::get(cx).update(cx, |c, cx| c.open(&format!("{}/issues", update::repo_page()), cx)));
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-h", Hide, None),
            KeyBinding::new("cmd-alt-h", HideOthers, None),
            KeyBinding::new("cmd-w", CloseWindow, None),
            KeyBinding::new("cmd-m", Minimize, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
            KeyBinding::new("escape", Escape, Some(settings::KEY_CONTEXT)),
        ]);
        set_menus(cx);

        cx.on_app_quit(|_| {
            sys::switcher::done_with();
            async {}
        })
        .detach();

        // The menu bar item: one click opens Settings, the other shows
        // its menu, of the sections, the updates and Quit.
        let (swap, shown, newer) = {
            let c = controller.read(cx);
            (c.config.menu_bar_swap, c.config.menu_bar_icon, c.update.available.clone())
        };
        if let Some(mut picks) = sys::status_item::install(&menu_lines(newer.as_deref()), swap, shown) {
            cx.spawn(async move |cx| {
                use futures::StreamExt as _;
                while let Some(pick) = picks.next().await {
                    cx.update(|cx| match pick {
                        sys::status_item::MenuPick::Settings => settings::show(None, cx),
                        sys::status_item::MenuPick::Line("quit") => cx.quit(),
                        sys::status_item::MenuPick::Line("updates") => show_updates(cx),
                        sys::status_item::MenuPick::Line(section) => settings::show(Some(section), cx),
                    });
                }
            })
            .detach();
        }

        // Which window was in front, each time another app comes forward.
        let mut activations = sys::activations();
        let c = controller.clone();
        cx.spawn(async move |cx| {
            use futures::StreamExt as _;
            while activations.next().await.is_some() {
                c.update(cx, |c, cx| c.app_activated(cx));
            }
        })
        .detach();

        // `TABFLIP_LIST="step;step"` plays a round's steps (`settings::go`) with no window open: `demo` with sample rows, or `press:tab` on the windows of the apps `TABFLIP_ONLY` names.
        if let Ok(steps) = std::env::var("TABFLIP_LIST") {
            if sys::switcher::may_act() {
                controller.update(cx, |c, cx| c.watch_changes(cx));
            }
            cx.spawn(async move |cx| {
                play(&steps, cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
            return;
        }
        if let Some(path) = std::env::var_os("TABFLIP_SHOT_SETTINGS") {
            // `TABFLIP_SETTINGS=<section>` picks the section shot, and
            // `TABFLIP_GO="step;step"` plays steps first (`settings::go`),
            // a moment apart.
            let section = std::env::var("TABFLIP_SETTINGS").ok().and_then(|s| settings::section_named(&s));
            let steps = std::env::var("TABFLIP_GO").unwrap_or_default();
            controller.update(cx, |c, _| c.listening = sys::ax::trusted());
            settings::show(section, cx);
            if sys::switcher::may_act() {
                controller.update(cx, |c, cx| c.watch_changes(cx));
            }
            cx.spawn(async move |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
                play(&steps, cx).await;
                cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
                cx.update(|cx| {
                    settings::shoot(&std::path::PathBuf::from(path), cx);
                    cx.quit();
                });
            })
            .detach();
            return;
        }
        if let Some(dir) = std::env::var_os("TABFLIP_DEMO_LOOP") {
            let dir = std::path::PathBuf::from(dir);
            cx.spawn(async move |cx| {
                for n in 0..4 {
                    cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                    sys::log(format_args!("demo {n}: show"));
                    cx.update(|cx| controller.update(cx, |c, cx| c.demo(cx)));
                    // Two rows down, a moment apart, as Tab does: the slide.
                    for _ in 0..2 {
                        cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
                        cx.update(|cx| controller.update(cx, |c, cx| c.demo_step(cx)));
                    }
                    cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
                    let path = dir.join(format!("demo{n}.png"));
                    cx.update(|cx| {
                        if let Some(panel) = controller.read(cx).panel() {
                            let _ = panel.update(cx, |_, window, _| sys::log(format_args!("demo {n}: shot {:?}", sys::shoot_window(window, &path))));
                        }
                        controller.update(cx, |c, cx| c.demo_close(cx));
                    });
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
            return;
        }
        if let Some(path) = std::env::var_os("TABFLIP_SHOT") {
            shot(controller, path.into(), cx);
            return;
        }

        controller.update(cx, |c, cx| {
            c.listen(cx);
            c.watch_trust(cx);
            c.watch_keyboard(cx);
            c.watch_changes(cx);
            c.watch_focus(cx);
            // Looked for once a day while that is on, here and as apps come
            // forward (`Controller::app_activated`).
            c.check_updates(true, cx);
        });
        if !controller.read(cx).listening {
            // Settings, on the section where Accessibility is given: Allow
            // there asks the system's own question.
            settings::show(Some("general"), cx);
        }
    });
}

/// Steps for a picture or a round, `;` between: `wait=<ms>`, and what
/// `settings::go` has, 400 ms apart where no wait is named after one.
async fn play(steps: &str, cx: &mut AsyncApp) {
    let steps: Vec<&str> = steps.split(';').filter(|s| !s.is_empty()).collect();
    for (i, step) in steps.iter().enumerate() {
        let wait = |s: &str| s.strip_prefix("wait=").and_then(|ms| ms.parse().ok()).map(std::time::Duration::from_millis);
        if let Some(wait) = wait(step) {
            cx.background_executor().timer(wait).await;
            continue;
        }
        if let Some(at) = step.strip_prefix("tap:") {
            // Both before the window has drawn again, as a tap on a trackpad may come.
            cx.update(|cx| {
                settings::go(&format!("down:{at}"), cx);
                settings::go(&format!("up:{at}"), cx);
            });
        } else if let Some(at) = step.strip_prefix("click:") {
            for half in ["down", "up"] {
                cx.update(|cx| settings::go(&format!("{half}:{at}"), cx));
                cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
            }
        } else {
            cx.update(|cx| settings::go(step, cx));
        }
        if steps.get(i + 1).is_none_or(|next| wait(next).is_none()) {
            cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
        }
    }
}

/// `TABFLIP_SHOT=<file.png>`: the panel shown with sample rows, written
/// to the file once it has come in, and the app quits.
fn shot(controller: Entity<controller::Controller>, path: std::path::PathBuf, cx: &mut App) {
    controller.update(cx, |c, cx| c.demo(cx));
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
        cx.update(|cx| {
            if let Some(panel) = controller.read(cx).panel() {
                let _ = panel.update(cx, |_, window, _| match sys::shoot_window(window, &path) {
                    Ok(()) => println!("{}", path.display()),
                    Err(e) => eprintln!("tabflip: {e}"),
                });
            }
            cx.quit();
        });
    })
    .detach();
}

/// `tabflip --try-update <bundle>`: the update done to a throwaway bundle.
fn try_update(bundle: &std::path::Path) {
    let latest = match update::latest() {
        Ok(Some(v)) => v,
        Ok(None) => return eprintln!("tabflip: nothing is published"),
        Err(e) => return eprintln!("tabflip: {e}"),
    };
    println!("latest {latest}");
    let file = match update::download(&latest, &|done, total| println!("  {done} of {}", total.map(|t| t.to_string()).unwrap_or("?".into()))) {
        Ok(f) => f,
        Err(e) => return eprintln!("tabflip: {e}"),
    };
    println!("downloaded {}", file.display());
    match update::install_into(&file, bundle, false) {
        Ok(()) => println!("swapped into {}", bundle.display()),
        Err(e) => eprintln!("tabflip: {e}"),
    }
}

/// `tabflip --list`: the windows in the switcher's order, one a line.
fn list() {
    use tabflip_core::label::{labels, Titled};
    use tabflip_core::order::{order, Recent, Used, Uses};
    if !sys::ax::trusted() {
        eprintln!("tabflip: Accessibility is not granted to this terminal; titles will be missing");
    }
    let apps = sys::windows::apps();
    let stack = sys::windows::on_screen();
    let mut windows = sys::windows::list(&apps, &stack, &[]).0;
    let alone: Vec<_> = apps.iter().filter(|a| windows.iter().all(|w| w.pid != a.pid)).map(sys::windows::Window::alone).collect();
    windows.extend(alone);
    // Nothing was seen used: as in a Tabflip just opened.
    let ix = order(&windows, sys::windows::Window::place, Used { stack: &stack, windows: &Uses::default(), apps: &Recent::default(), elsewhere: &[], front: sys::windows::front() }).0;
    let ordered: Vec<_> = ix.into_iter().map(|i| &windows[i]).collect();
    let titled: Vec<Titled> = ordered.iter().map(|w| Titled { app_name: &w.app_name, bundle_id: &w.bundle_id, title: &w.title }).collect();
    for (w, label) in ordered.iter().zip(labels(&titled)) {
        let mark = if w.minimized { " (minimized)" } else if w.app_hidden { " (hidden)" } else if w.alone { " (no window)" } else { "" };
        println!("{label:<26} {:<18} {:>6}  {}{mark}", w.app_name, w.id.map(|n| n.to_string()).unwrap_or_default(), w.title);
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: gpui's glob brings its own `test` attribute.
    use super::menu_lines;

    /// The menu bar's menu has a line for the updates, which names the
    /// version that waits, and every line has its icon.
    #[test]
    fn the_menu_names_a_newer_version() {
        let said = |newer| menu_lines(newer).into_iter().map(|l| (l.key, l.title, l.icon.is_empty())).collect::<Vec<_>>();
        assert!(said(None).contains(&("updates", "Check for Updates…".into(), false)));
        assert!(said(Some("9.9.9")).contains(&("updates", "Update to 9.9.9…".into(), false)));
        assert!(said(None).iter().all(|l| !l.2));
    }
}
