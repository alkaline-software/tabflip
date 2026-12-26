//! Settings, Tabflip's only window, drawn as Alkaline Software's other
//! apps draw theirs (`docs/design.md`): a rail of sections at the left,
//! under the window's traffic lights, and the chosen section's groups of
//! rows on cards at the right. General is the shortcut, how the app
//! stands on this Mac and Accessibility; Customize is how the list looks;
//! About is the title card, the source and the notes, and the updates,
//! the same in every product of the studio. The
//! window's language is chosen from a list at the right of General's
//! title.
//!
//! Opened from the menu bar item, by opening Tabflip again, and by itself
//! while Accessibility is missing. Tabflip is in the Dock exactly while
//! the window is open (`sys::in_dock`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, Root, Sizable as _};
use tabflip_core::keys::Act;
use tabflip_core::look::{self, Size};
use tabflip_core::shortcut::{Invalid, Shortcut};
use tabflip_core::update;

use crate::controller::{self, Controller};
use crate::i18n::{self, t, tf};
use crate::menu::{struck, Answers, Entry, Menus, Sign, Struck};
use crate::scroll::{self, Scrollers};
use crate::sys::{self, windows::Is, windows::Window as Win};
use crate::widgets::{choice_pill, hover_layer, key_caps, key_text, lit, mix, next_frame, page_in, run, small_pill, swallow_click, tip, weighted, wordmark, Lights as _, Motion, Press};

/// The settings' sections, in the rail's order: key, name (the key of
/// its other languages), icon.
pub const SECTIONS: &[(&str, &str, &str)] = &[
    ("general", "General", "icons/settings.svg"),
    ("customize", "Customize", "icons/sparkles.svg"),
    ("about", "About", "icons/info.svg"),
];

/// The window's key context: Escape closes a list that is open.
pub const KEY_CONTEXT: &str = "Settings";

/// The size every product's settings open at, so the studio's windows are one size. Never narrower, since the rows are laid out for that width; down to 460 tall, where the page scrolls.
const WINDOW_W: Pixels = px(820.);
const WINDOW_H: Pixels = px(600.);
const WINDOW_MIN: gpui::Size<Pixels> = gpui::Size { width: WINDOW_W, height: px(460.) };
/// The rail's width, and the page's margin at either side.
const RAIL_W: Pixels = px(190.);
const PAGE_X: Pixels = px(36.);
/// The window's top, clear for the traffic lights and dragged by.
const TOP_H: Pixels = px(52.);
/// What the widest controls at a row's right take, so those on a page
/// start and end together: the shortcut's field and Reset, the size's
/// choice, the highlight's swatches and field, the preview.
const CONTROL_W: Pixels = px(264.);
const FIELD_W: Pixels = px(168.);
/// A permission's state or button, and the update's button.
const PERMIT_W: Pixels = px(150.);
const UPDATE_W: Pixels = px(190.);
/// The language's list at General's top right.
const LANGUAGE_W: Pixels = px(136.);
const CARD_R: Pixels = px(12.);
/// How long a note beside a row's name stands before it goes, and how
/// long it takes to come and go (`line_noted`, `passing`).
const NOTE_FOR: Duration = Duration::from_secs(6);
const NOTE_FADE: Duration = Duration::from_millis(400);
/// How long a word over the page stands: what went wrong takes longer to read.
const NOTICE_FOR: Duration = Duration::from_secs(8);
/// The window fading into a new language.
const LANG_FADE: Duration = Duration::from_millis(260);
/// A line under a row's name that names keys: the caps are taller than its words.
const KEYS_LINE: f32 = 17.;

pub struct Settings {
    controller: Entity<Controller>,
    focus: FocusHandle,
    login: bool,
    /// Why the system refused the last turn of Launch at login, and where
    /// that is in its time beside the row's name (`at_draw`).
    login_error: Option<SharedString>,
    login_said: Cell<Said>,
    /// A highlight color of one's own, typed as hex.
    hex: Entity<InputState>,
    hex_error: bool,
    scroll: ScrollHandle,
    scrollers: Rc<Scrollers>,
    /// A press on the window's top or the rail that may become a drag.
    win_move: bool,
    motion: Motion,
    /// The list open and the one going, where the fields that drop them were
    /// drawn last, and what had the keyboard before.
    menus: Menus,
    language_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    left_out_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    before: Option<FocusHandle>,
    /// The apps to choose from, on their way.
    asking: Option<Task<()>>,
    /// How many lines the shortcut's own takes in a language, found once.
    lines: Cell<Option<(&'static str, f32)>>,
    _subscriptions: Vec<Subscription>,
}

impl Settings {
    fn new(controller: Entity<Controller>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&controller, |_, _, cx| cx.notify());
        // The field shows the color in use when it is one of one's own.
        let current = controller.read(cx).config.highlight().to_string();
        let typed = if look::preset(&current).is_none() { current } else { String::new() };
        let hex = cx.new(|cx| InputState::new(window, cx).placeholder("#rrggbb").default_value(typed));
        let changes = cx.subscribe(&hex, |this, hex, e: &InputEvent, cx| {
            if !matches!(e, InputEvent::Change) {
                return;
            }
            let text = hex.read(cx).value().to_string();
            // Kept as soon as it is a whole color; a part-typed one is only
            // marked once it is as long as a whole one.
            let ok = look::parse_hex(&text).is_some() && this.controller.update(cx, |c, cx| c.set_highlight(&text, cx));
            this.hex_error = !ok && !text.trim().is_empty() && text.trim().trim_start_matches('#').len() >= 6;
            cx.notify();
        });
        // Coming back to the window reads again what may have changed in
        // System Settings meanwhile: Login Items, and Accessibility, by
        // trying the tap. Left with the shortcut waiting for its keys, the
        // wait is over: every key pressed in the other app would be taken
        // for it, and none would reach that app.
        let back = cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.controller.update(cx, |c, cx| c.stop_recording(cx));
            } else {
                this.login = sys::launches_at_login();
                this.controller.update(cx, |c, cx| c.listen_soon(cx));
                cx.notify();
            }
        });
        Settings {
            controller,
            focus: cx.focus_handle(),
            login: sys::launches_at_login(),
            login_error: None,
            login_said: Cell::new(Said::New),
            hex,
            hex_error: false,
            scroll: ScrollHandle::new(),
            scrollers: Rc::default(),
            win_move: false,
            motion: Motion::default(),
            menus: Menus::default(),
            language_at: Rc::default(),
            left_out_at: Rc::default(),
            before: None,
            asking: None,
            lines: Cell::default(),
            _subscriptions: vec![observe, changes, back],
        }
    }
}

/// The window, its view, and the window server's number for it.
struct Open(WindowHandle<Root>, Entity<Settings>, u32);

impl Global for Open {}

/// A probe's step, for a picture of a state (`TABFLIP_GO`, main.rs):
/// `pick:language` and `pick:left` press the field of a list, `key:<key>`
/// sends the window a key, `move:<x>,<y>`, `down:<x>,<y>`,
/// `up:<x>,<y>` and `wheel:<x>,<y>,<dy>` the pointer's events (`click:<x>,<y>`
/// is a press and its release a few frames on), `fresh` has it drawn anew,
/// `language:<code>` sets
/// the language as a press on the list does, `section:<key>` another
/// section, `dark` and `light` the appearance, `untrusted` the
/// permission drawn as not given (and `asked`, as after one Allow),
/// `record` the shortcut's field waiting for keys, `check` a check for
/// updates as the button asks for one, `unreachable` a check that could
/// not reach GitHub, `newer` a newer version found, `downloading` its
/// download under way, `installing` and `failed` what comes of it,
/// `trouble` something that went wrong said over the page, `left:<id>` an
/// app left out, `shot=<path>` a picture there and then, `print` the list as
/// it stands. `demo`, `next`, `asked`, `gone` and `end` are the list's own
/// with sample rows; `press:<key>` gives it a key as the tap does (`tab`,
/// `back`, `esc`, `return`, `q`, `h`, `w`, `m`).
pub fn go(step: &str, cx: &mut App) {
    use tabflip_core::keys::Key;
    let list = controller::get(cx);
    match step {
        "demo" => return list.update(cx, |c, cx| c.demo(cx)),
        "next" => return list.update(cx, |c, cx| c.demo_step(cx)),
        "asked" => return list.update(cx, |c, cx| c.demo_asked(cx)),
        "gone" => return list.update(cx, |c, cx| c.demo_gone(cx)),
        "end" => return list.update(cx, |c, cx| c.demo_close(cx)),
        "print" => return println!("{}", list.read(cx).told()),
        s if s.starts_with("press:") => {
            let key = match &s["press:".len()..] {
                "tab" => Key::Trigger { back: false },
                "back" => Key::Trigger { back: true },
                "esc" => Key::Escape,
                "return" => Key::Release,
                "q" => Key::Act(Act::Quit),
                "h" => Key::Act(Act::Hide),
                "w" => Key::Act(Act::Close),
                "m" => Key::Act(Act::Minimize),
                other => return eprintln!("tabflip: no such key: {other}"),
            };
            return list.update(cx, |c, cx| c.press(key, cx));
        }
        s if s.starts_with("shot=") => {
            let path = std::path::PathBuf::from(&s["shot=".len()..]);
            match list.read(cx).panel().filter(|_| cx.try_global::<Open>().is_none()) {
                Some(panel) => {
                    let _ = panel.update(cx, |_, window, _| sys::shoot_window(window, &path)).map(|r| r.map_err(|e| eprintln!("tabflip: {e}")));
                }
                None => shoot(&path, cx),
            }
            return;
        }
        _ => {}
    }
    let Some(Open(handle, settings, _)) = cx.try_global::<Open>().map(|o| Open(o.0, o.1.clone(), o.2)) else { return };
    match step {
        "pick:language" | "pick:left" => {
            let left = step == "pick:left";
            let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| settings.update(cx, |s, cx| if left { s.toggle_left_out(window, cx) } else { s.toggle_language(window, cx) }));
        }
        s if s.starts_with("key:") => {
            if let Ok(key) = Keystroke::parse(&s["key:".len()..]) {
                let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| window.dispatch_keystroke(key, cx));
            }
        }
        // The pointer and its presses as events of the window, told to no view:
        // what changed and asked for no draw shows as a difference from the
        // picture after `fresh`.
        s if s.starts_with("move:") || s.starts_with("down:") || s.starts_with("up:") || s.starts_with("wheel:") => {
            let (what, at) = s.split_once(':').unwrap_or((s, ""));
            let at: Vec<f32> = at.split(',').filter_map(|n| n.parse().ok()).collect();
            let position = point(px(at.first().copied().unwrap_or(0.)), px(at.get(1).copied().unwrap_or(0.)));
            let _ = AnyWindowHandle::from(handle).update(cx, |_, window, cx| {
                let modifiers = Modifiers::default();
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
                match what {
                    "down" => drop(window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }), cx)),
                    "up" => drop(window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }), cx)),
                    "wheel" => {
                        let delta = ScrollDelta::Pixels(point(px(0.), px(at.get(2).copied().unwrap_or(0.))));
                        window.dispatch_event(PlatformInput::Scroll(ScrollEvent { position, delta, modifiers, touch_phase: TouchPhase::Moved, ..Default::default() }), cx);
                    }
                    _ => {}
                }
            });
        }
        "fresh" => {
            let _ = AnyWindowHandle::from(handle).update(cx, |_, window, _| window.refresh());
        }
        s if s.starts_with("left:") => list.update(cx, |c, cx| c.leave_out(&s["left:".len()..], true, cx)),
        "trouble" => list.update(cx, |c, cx| c.say(tf("The settings could not be written: {e}", &[("e", &"Operation not permitted (os error 1)")]), cx)),
        "installing" => list.update(cx, |c, cx| {
            c.update.available = Some("9.9.9".into());
            (c.update.installing, c.update.progress) = (true, None);
            c.update.said.set(Said::New);
            cx.notify();
        }),
        "failed" => list.update(cx, |c, cx| {
            c.update.available = Some("9.9.9".into());
            c.update.install_error = "the disk image would not mount: no mountable file systems".into();
            c.update.said.set(Said::New);
            cx.notify();
        }),
        "dark" | "light" => {
            let mode = if step == "dark" { gpui_component::ThemeMode::Dark } else { gpui_component::ThemeMode::Light };
            let _ = handle.update(cx, |_, window, cx| gpui_component::Theme::change(mode, Some(window), cx));
        }
        "untrusted" | "asked" => controller::get(cx).update(cx, |c, cx| {
            c.listening = false;
            c.asked_trust = step == "asked";
            cx.notify();
        }),
        "record" => controller::get(cx).update(cx, |c, cx| {
            c.recording = true;
            cx.notify();
        }),
        "check" => controller::get(cx).update(cx, |c, cx| c.check_updates(false, cx)),
        "unreachable" => controller::get(cx).update(cx, |c, cx| {
            c.update.answered = true;
            c.update.failed = Some("curl: (6) Could not resolve host: github.com".into());
            c.update.said.set(Said::New);
            cx.notify();
        }),
        "newer" => controller::get(cx).update(cx, |c, cx| {
            c.update.available = Some("9.9.9".into());
            c.update.said.set(Said::New);
            c.name_menu();
            cx.notify();
        }),
        "downloading" => controller::get(cx).update(cx, |c, cx| {
            c.update.available = Some("9.9.9".into());
            c.update.installing = true;
            c.update.progress = Some((4_200_000, Some(7_000_000)));
            c.update.said.set(Said::New);
            cx.notify();
        }),
        s if s.starts_with("language:") => controller::get(cx).update(cx, |c, cx| c.set_language(&s["language:".len()..], cx)),
        s if s.starts_with("section:") => show(SECTIONS.iter().find(|(k, _, _)| *k == &s["section:".len()..]).map(|(k, _, _)| *k), cx),
        other => eprintln!("tabflip: no such step: {other}"),
    }
}

/// The Settings window brought forward, opened if it is not, on `section`
/// when one is named, else where it was left.
pub fn show(section: Option<&'static str>, cx: &mut App) {
    let controller = controller::get(cx);
    if let Some(s) = section.filter(|s| SECTIONS.iter().any(|(k, _, _)| k == s)) {
        controller.update(cx, |c, cx| {
            c.section = s;
            cx.notify();
        });
    }
    if let Some(Open(handle, _, number)) = cx.try_global::<Open>() {
        let handle = *handle;
        if sys::minimized(*number) {
            sys::bring_back(*number);
        }
        if handle.update(cx, |_, window, _| window.activate_window()).is_ok() {
            sys::in_dock(true);
            cx.activate(true);
            return;
        }
    }
    sys::windows::forget_names();
    // In the Dock before the window opens, so it opens in front.
    sys::in_dock(true);
    let bounds = Bounds::centered(None, size(WINDOW_W, WINDOW_H), cx);
    let made: Rc<RefCell<Option<Entity<Settings>>>> = Rc::default();
    let keep = made.clone();
    let opened = cx.open_window_sync(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("Tabflip".into()), appears_transparent: true, traffic_light_position: Some(point(px(17.), px(19.))) }),
            window_min_size: Some(WINDOW_MIN),
            is_minimizable: true,
            focus: true,
            // The top of the window is the app's to drag by (`drag_region`):
            // left to AppKit, a press on a control there moved the window.
            app_owns_titlebar_drag: true,
            ..Default::default()
        },
        |window, cx| {
            window.observe_window_appearance(|window, cx| gpui_component::Theme::sync_system_appearance(Some(window), cx)).detach();
            gpui_component::Theme::sync_system_appearance(Some(window), cx);
            let view = cx.new(|cx| Settings::new(controller.clone(), window, cx));
            *keep.borrow_mut() = Some(view.clone());
            cx.new(|cx| Root::new(view, window, cx))
        },
    );
    let view = made.borrow_mut().take();
    match (opened, view) {
        (Ok(handle), Some(view)) => {
            let number = handle.update(cx, |_, window, _| {
                if std::env::var_os("TABFLIP_SHOT_SETTINGS").is_some() {
                    sys::keep_on_top(window);
                }
                sys::window_number(window)
            });
            let number = number.ok().flatten().unwrap_or(0);
            cx.set_global(Open(handle, view, number));
            cx.activate(true);
        }
        (Ok(_), None) => unreachable!("the window's build made the view"),
        (Err(e), _) => {
            eprintln!("tabflip: could not open Settings: {e}");
            sys::in_dock(false);
        }
    }
}

/// What a closed Settings window leaves: out of the Dock, and a recording
/// given up. Heard for every window that closes, by any way (the red
/// button, ⌘W, which never asks `on_window_should_close`), and acted on
/// only for Settings.
pub fn watch_close(cx: &mut App) {
    cx.on_window_closed(|cx, id| {
        let ours = cx.try_global::<Open>().is_some_and(|Open(h, ..)| h.window_id() == id);
        if !ours {
            return;
        }
        cx.remove_global::<Open>();
        sys::in_dock(false);
        let c = controller::get(cx);
        c.update(cx, |c, cx| c.stop_recording(cx));
    })
    .detach();
}

/// Tabflip's own window as a row of the list, while Settings are open: the
/// one window the list could not find, since an app asks every other of its
/// windows and never itself.
pub fn as_row(cx: &App) -> Option<Win> {
    let number = cx.try_global::<Open>()?.2;
    Some(Win { is: Is::Window(number), pid: std::process::id() as i32, id: Some(number), title: t("Settings").into(), app_name: "Tabflip".into(), bundle_id: sys::bundle_id().unwrap_or_default(), minimized: sys::minimized(number), app_hidden: false, alone: false, element: None })
}

/// What a letter does to that row (`sys::act` for every other).
pub fn act(what: Act, cx: &mut App) {
    match what {
        Act::Quit => cx.quit(),
        Act::Hide => cx.hide(),
        Act::Close => close(cx),
        Act::Minimize => {
            let Some((handle, number)) = cx.try_global::<Open>().map(|o| (o.0, o.2)) else { return };
            if sys::minimized(number) {
                sys::bring_back(number);
            } else {
                let _ = handle.update(cx, |_, window, _| window.minimize_window());
            }
        }
    }
    let c = controller::get(cx);
    cx.defer(move |cx| c.update(cx, |c, cx| c.look_anew(cx)));
}

/// ⌘W: Settings closed, when they are the window in front.
pub fn close(cx: &mut App) {
    if let Some(Open(handle, ..)) = cx.try_global::<Open>() {
        let handle = *handle;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
    }
}

/// `TABFLIP_SHOT_SETTINGS`: a picture of the Settings window.
pub fn shoot(path: &std::path::Path, cx: &mut App) {
    if let Some(Open(handle, ..)) = cx.try_global::<Open>() {
        let handle = *handle;
        let _ = handle.update(cx, |_, window, _| match sys::shoot_window(window, path) {
            Ok(()) => println!("{}", path.display()),
            Err(e) => eprintln!("tabflip: {e}"),
        });
    }
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::widgets::drawing(window, cx);
        self.scrollers.begin();
        let theme = cx.theme().clone();
        let (section, lang_at) = {
            let c = self.controller.read(cx);
            (c.section, c.lang_at)
        };
        let rows = match section {
            "customize" => self.customize(window, cx),
            "about" => self.about(cx),
            _ => self.general(window, cx),
        };
        let title = SECTIONS.iter().find(|(k, _, _)| *k == section).map(|(_, name, _)| t(name)).unwrap_or(t("General"));
        let notice = self.notice(cx);
        self.scrollers.name(&self.scroll);
        // A new language is faded into, rail and page alike, by when it was chosen.
        let fading = lang_at.map(|at| run(at, LANG_FADE)).filter(|(_, moving)| *moving).map(|(t, _)| t);
        let page = h_flex()
            .size_full()
            .items_stretch()
            .when_some(fading, |d, t| d.opacity(0.3 + 0.7 * t).child(next_frame()))
            .child(self.rail(section, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    // The window's top is dragged by, and holds the
                    // section's name, level with the traffic lights, as the
                    // Mac's own settings do. It fades in with the page. At
                    // General's right, the window's language; where a
                    // language's words leave no room for both, it goes under
                    // the title whole. Between the two is room for a word
                    // over the page.
                    .child(
                        Self::drag_region(h_flex().min_h(TOP_H).flex_wrap().flex_shrink_0().w_full().px(PAGE_X).items_center(), cx)
                            .child(page_in(format!("title-{section}"), h_flex().h(TOP_H).flex_shrink_0().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(title)))
                            .child(h_flex().flex_1().min_w(px(20.)).h(TOP_H).px(px(16.)).items_center().justify_end().children(notice))
                            .when(section == "general", |d| d.child(page_in("language-pick", h_flex().h(px(40.)).flex_shrink_0().w(LANGUAGE_W).child(self.language_field(cx))))),
                    )
                    .child(
                        div().relative().flex_1().min_h_0().child(
                            v_flex()
                                .id("settings-body")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .px(PAGE_X)
                                .pt(px(2.))
                                .pb(px(20.))
                                .child(page_in(format!("page-{section}"), v_flex().gap(px(18.)).children(rows))),
                        )
                        .vertical_scrollbar(&self.scroll),
                    ),
            );
        let menu = self.menus.render(Answers { pick: Self::pick, light: Self::light, close: Self::close_menu }, &self.scrollers, window, cx);
        div()
            .id("settings")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(theme.popover)
            .text_color(theme.foreground)
            // Escape puts away a list open here, and with none open closes
            // the window, as ⌘W does.
            .on_action(cx.listener(|this, _: &crate::Escape, window, cx| {
                if this.menus.open.is_some() {
                    this.close_menu(window, cx);
                } else {
                    window.remove_window();
                }
            }))
            // A list open has the keyboard, and nothing under it hears a key.
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let Some(menu) = &this.menus.open else { return };
                match struck(&menu.entries, this.menus.lit(), &e.keystroke) {
                    Struck::Past => return,
                    Struck::Nothing => {}
                    Struck::Close => this.close_menu(window, cx),
                    Struck::Pick(i) => this.pick(i, window, cx),
                    Struck::To(i) => {
                        this.menus.light(Some(i), true);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }))
            .child(scroll::router(&self.scrollers, cx.entity_id()))
            .child(page)
            .children(menu)
    }
}

impl Settings {
    /// What went wrong, in the room between the section's name and the
    /// window's right, which is there in every state: it stands a while and
    /// goes, and its whole words are in its label.
    fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let danger = cx.theme().danger;
        let (words, at) = {
            let n = self.controller.read(cx).notice.as_ref()?;
            (n.words.clone(), at_draw(&n.said, NOTICE_FOR)?)
        };
        let el = h_flex().gap(px(6.)).min_w_0().text_size(px(12.)).text_color(danger).child(Icon::default().path("icons/triangle-alert.svg").with_size(px(14.)).flex_shrink_0()).child({
            // Two lines at most; the rest is in its label.
            let whole = words.clone();
            div().id("notice").min_w_0().line_height(px(15.)).text_ellipsis().line_clamp(2).managed_tooltip(move |window, cx| tip(whole.clone(), window, cx)).child(words)
        });
        Some(self.passing("notice", at, el.into_any_element(), cx))
    }

    /// The rail of sections at the window's left, under its traffic
    /// lights: an icon and a name per section, the chosen one on a plate.
    /// General wears a dot while Accessibility is missing, and About
    /// while a newer Tabflip waits; each comes and goes in motion.
    fn rail(&self, current: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let c = self.controller.read(cx);
        let (wanting, waiting) = (!c.listening, c.update.available.is_some());
        Self::drag_region(
            v_flex()
                .w(RAIL_W)
                .h_full()
                .flex_shrink_0()
                .pt(TOP_H)
                .px(px(10.))
                .gap(px(2.))
                .bg(if theme.mode.is_dark() { theme.sidebar } else { theme.muted.opacity(0.5) })
                .border_r_1()
                .border_color(theme.border),
            cx,
        )
        .children(SECTIONS.iter().map(|&(key, label, icon)| {
            let active = key == current;
            let dot = (key == "general" && wanting) || (key == "about" && waiting);
            let moving = self.motion.amount(&format!("dot-{key}"), dot, cx);
            let dot = div().size(px(7.)).flex_shrink_0().rounded_full().bg(theme.primary).opacity(moving.unwrap_or(if dot { 1. } else { 0. })).when(moving.is_some(), |d| d.child(next_frame()));
            // The chosen one's plate and the pointer's are one ground, which
            // a press takes from the one to the other.
            let light = format!("rail-{key}");
            let there = crate::widgets::chosen(&light, active);
            h_flex()
                .id(SharedString::from(light.clone()))
                .relative()
                .h(px(30.))
                .px(px(10.))
                .gap(px(9.))
                .items_center()
                .rounded(px(8.))
                .cursor_pointer()
                .lights_or(light, active, theme.sidebar_accent.opacity(0.6), theme.sidebar_accent)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| {
                    // A list that came in as the press was made belongs to the page left.
                    if this.menus.open.is_some() {
                        this.close_menu(window, cx);
                    }
                    this.controller.update(cx, |c, cx| {
                        c.section = key;
                        cx.notify();
                    });
                    this.scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }))
                .child(Icon::default().path(icon).with_size(px(15.)).text_color(mix(theme.muted_foreground, theme.foreground, there)))
                .child(div().flex_1().min_w_0().text_size(px(13.)).child(weighted(t(label), there, theme.foreground, theme.sidebar_foreground)))
                .child(dot)
        }))
        .into_any_element()
    }

    /// General: the shortcut, how the app stands on this Mac, and the one
    /// permission.
    fn general(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let c = self.controller.read(cx);
        let (listening, recording) = (c.listening, c.recording);
        let shortcut = c.config.shortcut();
        let (shown, swapped, asked) = (c.config.menu_bar_icon, c.config.menu_bar_swap, c.asked_trust);
        let (note, wrong): (&'static str, bool) = if let Some(e) = &c.record_error {
            (e.said(), true)
        } else if recording {
            (RECORDING, false)
        } else if !listening {
            (NO_TRUST, false)
        } else if c.system_switcher_stuck {
            (STUCK, true)
        } else if shortcut.is_command_tab() {
            (REPLACES, false)
        } else {
            (HOLD, false)
        };
        let lines = self.note_lines(window);

        let field = div()
            .id("shortcut")
            .w(FIELD_W)
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(theme.muted)
            .border_1()
            .border_color(if recording { theme.primary } else { gpui::transparent_black() })
            .text_size(px(12.5))
            .map(|d| if recording { d.text_color(theme.muted_foreground).child(t("Press keys…")) } else { d.child(key_caps(&shortcut.to_string())) })
            .map(|d| {
                if listening {
                    d.cursor_pointer().on_click(cx.listener(|this, _, window, cx| {
                        swallow_click(window, cx);
                        this.controller.update(cx, |c, cx| if c.recording { c.stop_recording(cx) } else { c.start_recording(cx) });
                    }))
                } else {
                    d.opacity(0.5)
                }
            });
        let unchanged = shortcut == Shortcut::default() || recording;
        let reset = choice_pill("reset", "icons/rotate.svg", t("Reset"), Press::Quiet, unchanged, &theme).flex_1().when(!unchanged, |d| {
            d.on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.controller.update(cx, |c, cx| {
                    c.set_shortcut(Shortcut::default(), cx);
                });
            }))
        });
        let shortcut_control = h_flex().w(CONTROL_W).gap(px(8.)).child(field).child(reset).into_any_element();
        // One height whatever it says, so a press on the field moves nothing.
        let shortcut_note = div().min_h(px(lines * KEYS_LINE)).flex().items_start().when(wrong, |d| d.text_color(theme.danger)).child(key_text(t(note))).into_any_element();

        // A refusal stands beside the name for its time, in room the row
        // has in every state; the switch says what the system kept.
        let login_note = self.login_error.clone().and_then(|e| Some(self.passing("login-said", at_draw(&self.login_said, NOTE_FOR)?, noted("login-why", e, Some(theme.danger)), cx)));
        let login = self.motion.switch("login", self.login, Rc::new(|this: &mut Self, on, _, cx| {
            match sys::set_launch_at_login(on) {
                Ok(()) => this.login_error = None,
                Err(e) => this.login_error = Some(e.into()),
            }
            this.login_said.set(Said::New);
            this.login = sys::launches_at_login();
            cx.notify();
        }), cx);
        let menu_bar = self.motion.switch("menu-bar", shown, Rc::new(|this: &mut Self, on, _, cx| this.controller.update(cx, |c, cx| c.set_menu_bar_icon(on, cx))), cx);
        let swap = self.motion.switch("menu-swap", swapped, Rc::new(|this: &mut Self, on, _, cx| this.controller.update(cx, |c, cx| c.set_menu_bar_swap(on, cx))), cx);

        // Given: said so. Not given: Allow, the system's own question,
        // once; then the way to System Settings. The change plays once.
        let access = if listening {
            h_flex().h(px(28.)).w_full().gap(px(6.)).items_center().justify_center().rounded(px(8.)).bg(theme.success.opacity(0.1)).text_size(px(12.5)).text_color(theme.success).child(Icon::default().path("icons/check.svg").with_size(px(14.))).child(t("Allowed")).into_any_element()
        } else {
            let (icon, word) = if asked { ("icons/external-link.svg", t("Open Settings")) } else { ("icons/shield.svg", t("Allow")) };
            choice_pill("allow", icon, word, Press::Primary, false, &theme)
                .w_full()
                .on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.controller.update(cx, |c, cx| c.ask_trust(cx));
                }))
                .into_any_element()
        };
        // The one face comes in as the other goes; there is one of them at a time.
        let came = self.motion.amount("access", listening, cx).map(|t| if listening { t } else { 1. - t });
        let access = div().w(PERMIT_W).opacity(came.unwrap_or(1.)).child(access).when(came.is_some(), |d| d.child(next_frame())).into_any_element();
        let access_note: &'static str = if listening { t("To see every window and switch to it.") } else { t("Turn Tabflip on in the list; it starts by itself.") };

        vec![
            group(Some(t("Switcher")), vec![line(t("Shortcut"), Some(shortcut_note), shortcut_control, &theme)], &theme),
            group(
                Some(t("App")),
                vec![
                    line_noted(t("Launch at login"), login_note, login, &theme),
                    line(t("Show in menu bar"), Some(div().child(t("When hidden, open Tabflip again to come back here.")).into_any_element()), menu_bar, &theme),
                    line(t("Swap clicks"), Some(div().child(t("The menu on a left click, Settings on a right one.")).into_any_element()), swap, &theme),
                ],
                &theme,
            ),
            group(Some(t("Permissions")), vec![line(t("Accessibility"), Some(div().child(access_note).into_any_element()), access, &theme)], &theme),
        ]
    }

    /// Customize: the list's size and the selected row's color, with a
    /// row as the list will draw it.
    fn customize(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let c = self.controller.read(cx);
        let size_now = c.config.size();
        let highlight = c.config.highlight().to_string();

        let sizes = div()
            .w(CONTROL_W)
            .child(self.motion.segmented(
                "size",
                Size::ALL.iter().map(|s| (s.name(), "", t(s.name()).into())).collect(),
                size_now.name(),
                true,
                Rc::new(|this: &mut Self, key, _, cx| {
                    let size = Size::from_config(key);
                    this.controller.update(cx, |c, cx| c.set_size(size, cx));
                }),
                cx,
            ))
            .into_any_element();

        // The swatches in the appearance the list will be drawn in, each
        // named on a hover.
        let dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        let swatches = h_flex()
            .w(CONTROL_W)
            .justify_between()
            .children(look::PRESETS.iter().map(|p| {
                let on = look::preset(&highlight).is_some_and(|c| c.name == p.name);
                let name = p.name;
                div()
                    .id(name)
                    .size(px(26.))
                    .p(px(2.))
                    .rounded_full()
                    .border_2()
                    .border_color(if on { theme.foreground.opacity(0.7) } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .managed_tooltip(move |window, cx| tip(t(name), window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.controller.update(cx, |c, cx| c.set_highlight(name, cx));
                        this.hex.update(cx, |h, cx| h.set_value("", window, cx));
                        this.hex_error = false;
                    }))
                    .child(div().size_full().rounded_full().bg(rgb(if dark { p.dark } else { p.light })))
            }))
            .into_any_element();

        let own = look::preset(&highlight).is_none();
        let hex = h_flex()
            .w(CONTROL_W)
            .h(px(28.))
            .px(px(10.))
            .gap(px(8.))
            .items_center()
            .rounded(px(8.))
            .bg(gpui_component::input::ground(&theme))
            .border_1()
            .border_color(if self.hex_error { theme.danger } else if own { theme.primary } else { gpui::transparent_black() })
            .text_size(px(12.5))
            .child(div().size(px(14.)).flex_shrink_0().rounded_full().bg(rgb(look::highlight(&highlight, dark))).when(!own, |d| d.opacity(0.)))
            .child(div().flex_1().min_w_0().cursor_text().child(Input::new(&self.hex).appearance(false).bordered(false).small()))
            .into_any_element();
        let hex_note = if self.hex_error { Some(div().text_color(theme.danger).child(t("Not a color: #rrggbb or #rgb.")).into_any_element()) } else { Some(div().child(t("Any color, as hex.")).into_any_element()) };

        // A row as the list draws it, at the chosen size and color.
        let preview = {
            let k = size_now.scale();
            let pick = look::highlight(&highlight, dark);
            let text = if look::dark_text_on(pick) { rgb(0x1d1d1f).into() } else { gpui::white() };
            let row = h_flex()
                .w(CONTROL_W)
                .h(px(30. * k))
                .px(px(9. * k))
                .gap(px(8. * k))
                .rounded(px(7. * k))
                .bg(rgb(pick))
                .text_color(text)
                .child(div().size(px(16. * k)).flex_shrink_0().rounded(px(4. * k)).bg(text.opacity(0.35)))
                .child(div().text_size(px(13. * k)).child("Gmail"))
                .child(div().ml_auto().text_size(px(11. * k)).opacity(0.75).child("Google Chrome"));
            // In the room its largest takes, so a press on Size moves nothing.
            h_flex().h(px(30. * Size::Large.scale())).child(row).into_any_element()
        };

        vec![
            group(
                Some(t("The list")),
                vec![
                    line(t("Size"), None, sizes, &theme),
                    line(t("Accent"), None, swatches, &theme),
                    line(t("Your own color"), hex_note, hex, &theme),
                    line(t("Preview"), None, preview, &theme),
                ],
                &theme,
            ),
            group(Some(t("Apps")), vec![line(t("Leave out"), None, self.left_out_field(cx), &theme)], &theme),
        ]
    }

    /// About, the same in every product: the title card, set as a film's first one is; under it the pills to the source and the release's notes; then the updates, what a check found with the one button that checks or installs, and whether to look once a day. The update is fetched and put in place by Tabflip itself, which then opens again as the new version.
    fn about(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let current = update::current_version();
        let site = update::repo_page();
        let open_site = {
            let site = site.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| open(&site, cx)
        };
        let studio_lit = lit("about-studio");
        let studio = div()
            .id("about-studio")
            .relative()
            .cursor_pointer()
            .text_color(mix(theme.foreground, theme.link, studio_lit))
            .text_decoration_1()
            .text_decoration_color(mix(theme.foreground.opacity(0.35), theme.link, studio_lit))
            .child(hover_layer("about-studio"))
            .on_click(|_, _, cx| open("https://github.com/alkaline-software", cx))
            .child("Alkaline Software")
            .into_any_element();
        let title = v_flex()
            .w_full()
            .items_center()
            .pt(px(30.))
            .pb(px(28.))
            .child(weave(t("{studio} presents"), vec![("studio", studio)], h_flex().text_size(px(14.)).text_color(theme.muted_foreground)))
            .child(div().id("about-icon").relative().mt(px(18.)).cursor_pointer().opacity(1. - 0.18 * lit("about-icon")).child(hover_layer("about-icon")).on_click(open_site.clone()).child(img("icon/icon-512.png").size(px(88.)).flex_shrink_0()))
            .child(div().id("about-name").relative().mt(px(6.)).cursor_pointer().opacity(1. - 0.18 * lit("about-name")).child(hover_layer("about-name")).on_click(open_site).child(wordmark("Tabflip", 42., theme.link, cx)))
            .child(div().mt(px(4.)).text_size(px(12.5)).text_color(theme.muted_foreground).child(tf("Version {v}", &[("v", &current)])))
            .into_any_element();
        let go = |id: &'static str, icon: &'static str, label: &'static str, url: String| small_pill(id, icon, label, Press::Quiet, false, &theme).h(px(28.)).on_click(move |_, _, cx| open(&url, cx));
        let pills = h_flex().w_full().justify_center().pt(px(4.)).gap(px(8.)).child(go("about-source", "icons/github.svg", "GitHub", site.clone())).child(go("about-notes", "icons/file-text.svg", t("Release Notes"), update::release_page(current))).child(small_pill("about-licenses", "icons/book-open.svg", t("Licenses"), Press::Quiet, false, &theme).h(px(28.)).on_click(|_, _, cx| {
            if !crate::licenses::show() {
                controller::get(cx).update(cx, |c, cx| c.say(tf("No app on this computer opens {what}", &[("what", &"licenses.txt")]), cx));
            }
        })).into_any_element();

        let c = self.controller.read(cx);
        let auto_on = c.config.check_updates;
        let u = &c.update;
        // What a check found, or how far an install is. The version is on
        // the title card above, and a newer one on the button.
        let mut why = None;
        let said: String = if u.installing {
            match u.progress {
                Some((done, Some(total))) if total > 0 => tf("Downloading… {p}%", &[("p", &(done * 100 / total))]),
                Some(_) => t("Downloading…").into(),
                None => t("Installing… Tabflip restarts by itself.").into(),
            }
        } else if !u.install_error.is_empty() {
            tf("The update did not go through: {e}", &[("e", &u.install_error)])
        } else if u.checking {
            String::new()
        } else if let Some(e) = &u.failed {
            why = Some(e.clone());
            t("Could not reach GitHub.").into()
        } else if u.answered && u.available.is_none() {
            t("Up to date.").into()
        } else {
            String::new()
        };
        let (checking, installing, available) = (u.checking, u.installing, u.available.clone());
        let clock = (!installing && (!said.is_empty() || available.is_some())).then(|| at_draw(&u.said, NOTE_FOR));
        // Beside the row's name: the words, or the new release's notes
        // when nothing else is said. Progress stays while it goes on;
        // anything else passes (`passing`).
        let note = if !said.is_empty() {
            Some(noted_why("update-why", said.into(), why.map(SharedString::from), None))
        } else {
            available.clone().map(|v| {
                let url = update::release_page(&v);
                let (ink, notes_lit) = (theme.muted_foreground, lit("update-notes"));
                div()
                    .id("update-notes")
                    .relative()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_color(mix(ink, theme.link, notes_lit))
                    .text_decoration_1()
                    .text_decoration_color(mix(ink.opacity(0.6), theme.link, notes_lit))
                    .child(hover_layer("update-notes"))
                    .on_click(move |_, _, cx| open(&url, cx))
                    .child(t("Release notes"))
                    .into_any_element()
            })
        };
        let note = match clock {
            Some(at) => note.and_then(|n| Some(self.passing("update-said", at?, n, cx))),
            None => note,
        };
        let button = match (available, installing) {
            (Some(v), false) => choice_pill("update-now", "icons/download.svg", tf("Update to {v}", &[("v", &v)]), Press::Primary, false, &theme).w(UPDATE_W).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.controller.update(cx, |c, cx| c.install_update_now(cx));
            })),
            (_, true) => choice_pill("update-busy", "icons/download.svg", t("Updating…"), Press::Quiet, true, &theme).w(UPDATE_W),
            (None, false) => choice_pill("update-check", "icons/refresh.svg", if checking { t("Checking…") } else { t("Check for updates") }, Press::Quiet, checking, &theme).w(UPDATE_W).when(!checking, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.controller.update(cx, |c, cx| c.check_updates(false, cx));
                }))
            }),
        }
        .into_any_element();
        let auto = self.motion.switch("update-auto", auto_on, Rc::new(|this: &mut Self, on, _, cx| this.controller.update(cx, |c, cx| c.set_check_updates(on, cx))), cx);
        let updates = div().w_full().pt(px(12.)).child(group(None, vec![line_noted(t("Updates"), note, button, &theme), line(t("Check automatically"), None, auto, &theme)], &theme)).into_any_element();
        vec![group(None, vec![title], &theme), pills, updates]
    }

    /// A note at this draw (`at_draw`): fading in or out over `NOTE_FADE`. A
    /// frame is asked for when the stand or the fade this draw started ends,
    /// since nothing else moves then.
    fn passing(&self, id: &'static str, (out, wake): (bool, Option<Duration>), note: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        if let Some(wait) = wake {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let key = ElementId::Name(format!("{id}-{}", if out { "out" } else { "in" }).into());
        // It may shrink, so words cut to the room there is end in an ellipsis.
        div().min_w_0().child(note).with_animation(key, Animation::new(NOTE_FADE).with_easing(ease_out_quint()), move |d, t| d.opacity(if out { 1. - t } else { t })).into_any_element()
    }

    /// How many lines the shortcut's own takes at most, whatever it says, in
    /// the language in use. That macOS keeps its ⌘Tab is a fault nobody
    /// should meet, and makes its own room.
    fn note_lines(&self, window: &Window) -> f32 {
        let language = i18n::now();
        if let Some((of, lines)) = self.lines.get().filter(|(of, _)| *of == language) {
            let _ = of;
            return lines;
        }
        // The row less its padding, its gap and its control.
        let room = f32::from(WINDOW_W - RAIL_W - PAGE_X * 2. - CONTROL_W) - 2. - 14. * 2. - 16.;
        let wide = |words: &str| {
            let run = TextRun { len: words.len(), font: font(".SystemUIFont"), color: gpui::black(), background_color: None, underline: None, strikethrough: None };
            // A cap is wider than its sign, by as much as its padding.
            let caps = words.chars().filter(|c| "⌘⌥⇧⌃".contains(*c)).count() as f32 * 9. + words.matches("Tab").count() as f32 * 9.;
            f32::from(window.text_system().shape_line(words.to_string().into(), px(11.5), &[run], None).width) + caps
        };
        let said = [RECORDING, NO_TRUST, REPLACES, HOLD].into_iter().chain(Invalid::ALL.iter().map(|e| e.said()));
        let lines = if said.map(|s| wide(t(s))).fold(0., f32::max) > room * 0.97 { 2. } else { 1. };
        self.lines.set(Some((language, lines)));
        lines
    }

    /// The field at General's title's right that opens the language's
    /// list: the language by the system's, or by its flag and letters,
    /// in the middle, and the mark of a list at the right. A press on it
    /// is not a drag of the top.
    fn language_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let language = self.controller.read(cx).config.language.clone();
        let (sign, label) = match i18n::CHOICES.iter().find(|(c, _, _)| *c == language) {
            Some((_, flag, letters)) => (img(*flag).w(px(17.)).h(px(12.)).flex_shrink_0().into_any_element(), *letters),
            None => (Icon::default().path("icons/globe.svg").with_size(px(14.)).text_color(theme.muted_foreground).into_any_element(), t("System")),
        };
        // As far from both ends as the list's mark is from its own, so the
        // words sit in the middle.
        let words = h_flex().flex_1().min_w_0().px(px(18.)).gap(px(7.)).items_center().justify_center().child(sign).child(div().min_w_0().truncate().child(label));
        field("language", self.menus.is_open("language"), &self.language_at, words, &theme).on_click(cx.listener(|this, _, window, cx| this.toggle_language(window, cx))).into_any_element()
    }

    /// The field that opens the list of the apps, to say which stay out of
    /// the switcher's: it names those that do.
    fn left_out_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let names: Vec<String> = {
            let ids = &self.controller.read(cx).config.left_out;
            let mut names: Vec<String> = ids.iter().map(|id| sys::windows::app_name(id)).collect();
            names.sort_by_key(|n| n.to_lowercase());
            names
        };
        let none = names.is_empty();
        let said: SharedString = if none { t("None").into() } else { names.join(", ").into() };
        let whole = said.clone();
        let words = div().flex_1().min_w_0().truncate().when(none, |d| d.text_color(theme.muted_foreground)).child(said);
        div()
            .w(CONTROL_W)
            .child(
                field("left-out", self.menus.is_open("left-out"), &self.left_out_at, words, &theme)
                    .when(!none, |d| d.managed_tooltip(move |window, cx| tip(whole.clone(), window, cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_left_out(window, cx))),
            )
            .into_any_element()
    }

    fn toggle_language(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let language = self.controller.read(cx).config.language.clone();
        let system = Entry { id: "system".into(), sign: Sign::Icon("icons/globe.svg"), label: t("System").into(), chosen: language == "system", apart: false };
        let others = i18n::CHOICES.iter().enumerate().map(|(i, (code, flag, letters))| Entry { id: (*code).into(), sign: Sign::Flag(flag), label: (*letters).into(), chosen: *code == language, apart: i == 0 });
        let entries = std::iter::once(system).chain(others).collect();
        self.toggle("language", self.language_at.get(), false, entries, window, cx);
    }

    /// The apps running that the list would have, and those left out already, running or not, by their names: asked off the main thread, and the list opens as they are in. A second press before that takes the first back.
    fn toggle_left_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menus.is_open("left-out") {
            return self.close_menu(window, cx);
        }
        if self.asking.take().is_some() {
            return;
        }
        let section = self.controller.read(cx).section;
        let out = self.controller.read(cx).config.left_out.clone();
        let asked = cx.background_executor().spawn_with_priority(Priority::High, async move { (sys::windows::choices(&out, 34.), out) });
        self.asking = Some(cx.spawn_in(window, async move |this, cx| {
            let (choices, out) = asked.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.asking = None;
                if this.controller.read(cx).section != section {
                    return;
                }
                let entries = choices.into_iter().map(|c| Entry { sign: Sign::App(c.icon.map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png)))), chosen: out.contains(&c.id), id: c.id.into(), label: c.name.into(), apart: false }).collect();
                this.toggle("left-out", this.left_out_at.get(), true, entries, window, cx);
            });
        }));
    }

    /// A press on a field: its list opens, or, open, closes. The list has the keyboard while it is open, and what had it before has it back.
    fn toggle(&mut self, what: &'static str, at: Option<Bounds<Pixels>>, ticks: bool, entries: Vec<Entry>, window: &mut Window, cx: &mut Context<Self>) {
        if self.menus.is_open(what) {
            return self.close_menu(window, cx);
        }
        let Some(at) = at else { return };
        gpui_component::tooltip::hide_tooltips(window, cx);
        self.before = window.focused(cx);
        window.focus(&self.focus, cx);
        self.menus.show(what, at, ticks, entries);
        cx.notify();
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(before) = self.before.take() {
            window.focus(&before, cx);
        }
        self.menus.close(cx);
    }

    fn light(&mut self, to: Option<usize>, cx: &mut Context<Self>) {
        if self.menus.light(to, false) {
            cx.notify();
        }
    }

    /// A row of the open list taken: a language, and the list goes; an app, on or off, and it stays.
    fn pick(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menus.open else { return };
        let ticks = menu.ticks;
        let Some(e) = menu.entries.get_mut(i) else { return };
        let (id, was) = (e.id.clone(), e.chosen);
        if ticks {
            e.chosen = !was;
            self.controller.update(cx, |c, cx| c.leave_out(&id, !was, cx));
            cx.notify();
            return;
        }
        self.close_menu(window, cx);
        if !was {
            self.controller.update(cx, |c, cx| c.set_language(&id, cx));
        }
    }

    /// A part of the window it can be dragged by, as a title bar is: the
    /// window's top and the rail. A double click does what the system's
    /// title bar does on one.
    fn drag_region(el: Div, cx: &mut Context<Self>) -> Div {
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, window, _| {
                this.win_move = ev.click_count != 2;
                if ev.click_count == 2 {
                    window.titlebar_double_click();
                }
            }),
        )
        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, _| {
            if !std::mem::take(&mut this.win_move) {
                return;
            }
            if ev.pressed_button == Some(MouseButton::Left) {
                window.start_window_move();
            }
        }))
    }
}

/// What the shortcut's own line says, by how it stands.
const RECORDING: &str = i18n::phrase("Press the keys, or Esc to keep the old one.");
const NO_TRUST: &str = i18n::phrase("Allow Accessibility below first.");
const STUCK: &str = i18n::phrase("macOS kept its own ⌘Tab; try ⌥Tab.");
const REPLACES: &str = i18n::phrase("Replaces the Mac's own ⌘Tab while Tabflip runs.");
const HOLD: &str = i18n::phrase("Hold it, press again to move down, let go to switch.");

/// A page opened, from a press that has no view of its own at hand.
fn open(url: &str, cx: &mut App) {
    controller::get(cx).update(cx, |c, cx| c.open(url, cx));
}

/// A field that drops a list: what is chosen, the mark of a list at its
/// right, lit under the pointer and while its list is open. It notes where it
/// is drawn, for the list to hang off it.
fn field(id: &'static str, open: bool, at: &Rc<Cell<Option<Bounds<Pixels>>>>, words: Div, theme: &gpui_component::Theme) -> Stateful<Div> {
    let at = at.clone();
    let over = theme.muted_foreground.opacity(0.16);
    let light = format!("field-{id}");
    h_flex()
        .id(id)
        .relative()
        .w_full()
        .h(px(28.))
        .px(px(10.))
        .gap(px(8.))
        .items_center()
        .rounded(px(8.))
        .bg(mix(theme.muted, over, lit(&light).max(crate::widgets::chosen(&light, open))))
        .child(hover_layer(light))
        .cursor_pointer()
        .text_size(px(12.5))
        // A press on it is not a drag of the window's top.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(words)
        .child(div().absolute().right(px(10.)).top_0().bottom_0().flex().items_center().child(Icon::default().path("icons/chevrons-up-down.svg").with_size(px(13.)).text_color(theme.muted_foreground)))
        .child(canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {}).absolute().inset_0())
}

/// A group of the settings: its name over it, small and quiet, in line
/// with the rows' names, and its rows on one card.
fn group(title: Option<&'static str>, rows: Vec<AnyElement>, theme: &gpui_component::Theme) -> AnyElement {
    v_flex()
        .gap(px(6.))
        .when_some(title, |d, t| d.child(div().min_h(px(20.)).px(px(14.)).flex().items_center().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(theme.muted_foreground).child(t)))
        .child(
            v_flex()
                .w_full()
                .rounded(CARD_R)
                .border_1()
                .border_color(theme.border)
                .bg(card_ground(theme))
                .children(rows.into_iter().enumerate().map(|(i, row)| div().when(i > 0, |d| d.border_t_1().border_color(theme.border)).child(row))),
        )
        .into_any_element()
}

/// A card's ground: a shade off the page.
fn card_ground(theme: &gpui_component::Theme) -> Hsla {
    if theme.mode.is_dark() {
        theme.sidebar
    } else {
        theme.muted.opacity(0.4)
    }
}

/// A row of a card: its name, and under it a line where the name does not
/// say it all; its control at the right.
fn line(title: &'static str, detail: Option<AnyElement>, control: AnyElement, theme: &gpui_component::Theme) -> AnyElement {
    h_flex()
        .min_h(px(46.))
        .px(px(14.))
        .py(px(8.))
        .gap(px(16.))
        .items_center()
        .child(v_flex().flex_1().min_w_0().gap(px(1.)).child(div().text_size(px(13.)).child(title)).children(detail.map(|d| div().text_size(px(11.5)).line_height(px(15.)).text_color(theme.muted_foreground).child(d))))
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// Where a note a press left is in its time (`at_draw`): not drawn yet,
/// drawn since an instant, or fading out since one. `New` again at each
/// new thing to say.
#[derive(Clone, Copy, Default)]
pub(crate) enum Said {
    #[default]
    New,
    Since(Instant),
    Going(Instant),
}

/// Where a note is at this draw, moved on (`Said`): it fades in as it is
/// first drawn, stands `stay`, then fades out over `NOTE_FADE` from
/// the first frame after that; none once it has gone. With it, whether
/// it is fading out, and, at a draw that starts the stand or the fade,
/// the wait after which to draw again (`Settings::passing`). The fade out is timed
/// from the frame that starts it: the system wakes a timer of six
/// seconds up to a tenth of its wait late, to gather wakeups, and a fade
/// timed from the note's first drawing was cut to a frame or two.
fn at_draw(said: &Cell<Said>, stay: Duration) -> Option<(bool, Option<Duration>)> {
    let now = Instant::now();
    Some(match said.get() {
        Said::New => {
            said.set(Said::Since(now));
            (false, Some(stay))
        }
        Said::Since(t) if now.duration_since(t) < stay => (false, None),
        Said::Since(_) => {
            said.set(Said::Going(now));
            (true, Some(NOTE_FADE))
        }
        Said::Going(t) if now.duration_since(t) < NOTE_FADE => (true, None),
        Said::Going(_) => return None,
    })
}

/// A row whose name has a passing note beside it, on the name's own line,
/// in room the row has in every state: the row is one height with the
/// note or without it (`docs/design.md`, A press moves nothing).
fn line_noted(title: &'static str, note: Option<AnyElement>, control: AnyElement, theme: &gpui_component::Theme) -> AnyElement {
    h_flex()
        .min_h(px(46.))
        .px(px(14.))
        .py(px(8.))
        .gap(px(16.))
        .items_center()
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(10.))
                .items_baseline()
                .child(div().flex_shrink_0().text_size(px(13.)).child(title))
                .children(note.map(|n| div().min_w_0().flex().text_size(px(11.5)).text_color(theme.muted_foreground).child(n))),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// A note's words on one line, in `ink` when it is not the muted one;
/// cut, its whole words are in its label.
fn noted(id: &'static str, words: SharedString, ink: Option<Hsla>) -> AnyElement {
    noted_why(id, words, None, ink)
}

/// The same with a reason, which its label gives in their place.
fn noted_why(id: &'static str, words: SharedString, why: Option<SharedString>, ink: Option<Hsla>) -> AnyElement {
    let whole = why.unwrap_or_else(|| words.clone());
    div().id(id).min_w_0().truncate().when_some(ink, |d, ink| d.text_color(ink)).managed_tooltip(move |window, cx| tip(whole.clone(), window, cx)).child(words).into_any_element()
}

/// A sentence with things that are not words in it (links), in the
/// language in use: `{name}` in the translated sentence is where each
/// goes, so each language puts them where its order wants them.
fn weave(sentence: &str, mut things: Vec<(&str, AnyElement)>, row: Div) -> Div {
    let mut row = row;
    let mut rest = sentence;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|c| open + c) else { break };
        if open > 0 {
            row = row.child(rest[..open].to_string());
        }
        let name = &rest[open + 1..close];
        if let Some(i) = things.iter().position(|(n, _)| *n == name) {
            row = row.child(things.remove(i).1);
        }
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        row = row.child(rest.to_string());
    }
    row
}
