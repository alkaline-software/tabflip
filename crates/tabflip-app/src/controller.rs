//! The switcher at work: keys in from the tap, the core's states, and what
//! each effect does on the Mac. One per app, held as a global entity that
//! the panel and Settings both read.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::*;
use tabflip_core::config::Config;
use tabflip_core::keys::{Act, Key};
use tabflip_core::label::{self, Titled};
use tabflip_core::order::{self, Recent, Used, Uses};
use tabflip_core::shortcut::{Invalid, Shortcut};
use tabflip_core::switcher::{Effect, Switcher};
use tabflip_core::update;

use crate::i18n::tf;
use crate::panel::Panel;
use settings_panel::Said;
use crate::sys::windows::{App as Running, Is, Window as Win};
use crate::sys::{self, tap::Told};

/// One row of the list.
#[derive(Clone)]
pub struct Row {
    pub is: Is,
    pub label: SharedString,
    pub app: SharedString,
    pub icon: Option<Arc<Image>>,
    /// An app with no window here: its name is its label.
    pub alone: bool,
}

/// The rows a list lost while it was up, among those it kept: what the
/// panel draws while they go. Counted, so each going plays once.
#[derive(Default)]
pub struct Going {
    pub serial: u32,
    pub rows: Rc<Vec<(Row, bool)>>,
}

pub struct Controller {
    pub config: Config,
    switcher: Switcher,
    windows: Vec<Win>,
    pub rows: Rc<Vec<Row>>,
    pub going: Going,
    /// The rows a letter asked to go, whose app has not let them go yet: an
    /// app may take its time to quit, or ask something first.
    pub asked: HashSet<Is>,
    /// The apps asked to quit in this round: with their windows gone they are on their way, and not apps with no window.
    quitting: HashSet<i32>,
    /// The windows and the apps as last looked at, shown at once while a round's own look is taken.
    known: Vec<Win>,
    known_apps: Vec<Running>,
    /// When the shortcut was pressed: the list's delay counts from there.
    pressed: Instant,
    /// The windows and the apps as they were last used.
    uses: Uses,
    recent_apps: Recent,
    /// Which window has the keyboard, asked so many times: an answer to an older question than the last heard is dropped.
    asks: u64,
    heard: u64,
    /// The app in front, watched for another of its windows taking the keyboard.
    front_watch: Option<(i32, sys::ax::Watch)>,
    icons: HashMap<i32, Option<Arc<Image>>>,
    panel: Option<WindowHandle<Panel>>,
    /// A look taken again while the list is up is out, and another is wanted after it.
    looking: bool,
    look_again: bool,
    /// The windows a letter was pressed on, watched until the round is over.
    watched: Vec<sys::ax::Watch>,
    /// The tap is running: Accessibility is granted and the keys are seen.
    pub listening: bool,
    /// It was once and is not to be trusted at its word again (`settle_trust`).
    was_lost: bool,
    /// Settings is waiting for a shortcut, and what was wrong with the last
    /// one pressed.
    pub recording: bool,
    pub record_error: Option<Invalid>,
    /// The system's ⌘Tab could not be switched off.
    pub system_switcher_stuck: bool,
    /// Allow was pressed in this launch: the system asks only once in an
    /// app's life, so the next press opens Privacy & Security itself.
    pub asked_trust: bool,
    /// When the language was last changed: the window fades into each new one.
    pub lang_at: Option<Instant>,
    /// The section Settings are on.
    pub section: &'static str,
    pub update: UpdateView,
    /// Something that went wrong, said over the page in Settings for a while.
    pub notice: Option<Notice>,
}

/// What went wrong, and where it is in its time (`settings_panel::passing`).
pub struct Notice {
    pub words: SharedString,
    pub said: std::cell::Cell<Said>,
}

/// What Settings say of updates: a check under way, what the last one
/// found, and the download and install as they go.
#[derive(Default)]
pub struct UpdateView {
    pub checking: bool,
    /// A check asked for by the button has come back.
    pub answered: bool,
    /// When the last check began, for one that failed not to be tried again at every turn.
    pub tried: Option<Instant>,
    /// A newer published version.
    pub available: Option<String>,
    /// Why the last check could not reach GitHub.
    pub failed: Option<String>,
    pub installing: bool,
    /// Bytes fetched and the total when known; None once installing.
    pub progress: Option<(u64, Option<u64>)>,
    pub install_error: String,
    /// Where the note beside Updates is in its time
    /// (`settings_panel::passing`); `New` again at each new thing to say.
    pub said: std::cell::Cell<Said>,
}

/// What the update thread says as it goes.
enum UpdateEvent {
    Downloading { done: u64, total: Option<u64> },
    Installing,
    Relaunch,
    Failed(String),
}

/// What one look at the windows found (`Controller::look`).
struct Look {
    /// The apps that are running and are in the list.
    apps: Vec<Running>,
    windows: Vec<Win>,
    stack: Vec<u32>,
    /// The window with the keyboard and its app, and which asking it was.
    focused: Option<(u32, i32)>,
    ask: u64,
    /// The windows used that are on another desktop.
    elsewhere: Vec<u32>,
    /// The apps that did not answer.
    silent: Vec<i32>,
    /// The windows in the list as it was looked at again.
    held: Vec<u32>,
}

/// What is asked on the main thread as a round begins: the app in front, and Tabflip's own window while it is open. The rest is asked off it (`Controller::look`): which of two hundred processes are apps took 8 ms there, and the window server's stack up to as much, by which each list came late.
struct Here {
    /// The one just picked in the list, while the system does not say so yet (`Uses::front`).
    front: Option<i32>,
    own: Option<Win>,
}

/// How many of the windows last used are asked after on the other desktops. A quick press goes to the first of them.
const ELSEWHERE: usize = 16;

pub struct Global_(pub Entity<Controller>);

impl Global for Global_ {}

pub fn get(cx: &App) -> Entity<Controller> {
    cx.global::<Global_>().0.clone()
}

impl Controller {
    pub fn new() -> Self {
        let config = Config::load();
        sys::tap::set_shortcut(config.shortcut());
        // One found by an earlier launch's check waits still.
        let available = Some(config.latest.clone()).filter(|v| update::is_newer(v, update::current_version()));
        Self {
            config,
            switcher: Switcher::default(),
            windows: Vec::new(),
            rows: Rc::default(),
            going: Going::default(),
            asked: HashSet::new(),
            quitting: HashSet::new(),
            known: Vec::new(),
            known_apps: Vec::new(),
            pressed: Instant::now(),
            uses: Uses::default(),
            recent_apps: Recent::default(),
            asks: 0,
            heard: 0,
            front_watch: None,
            icons: HashMap::new(),
            panel: None,
            looking: false,
            look_again: false,
            watched: Vec::new(),
            listening: false,
            was_lost: false,
            recording: false,
            record_error: None,
            system_switcher_stuck: false,
            asked_trust: false,
            lang_at: None,
            section: "general",
            update: UpdateView { available, ..Default::default() },
            notice: None,
        }
    }

    pub fn selected(&self) -> Option<usize> {
        self.switcher.selected()
    }

    pub fn set_panel(&mut self, panel: WindowHandle<Panel>) {
        self.panel = Some(panel);
    }

    /// Start seeing the keyboard, once Accessibility allows it. Keys are
    /// handled as they come, for the app's life.
    ///
    /// Whether it is allowed is whether the tap can be made, never
    /// `AXIsProcessTrusted` alone: a running process reads that once, and
    /// after a grant in System Settings it went on saying no until the
    /// app was opened again. A tap made while the app is not in the list
    /// has the system ask, so one is tried only while that flag says yes
    /// or after Allow was pressed in this launch (the system has asked
    /// then, and a refused tap asks nothing more).
    pub fn listen(&mut self, cx: &mut Context<Self>) {
        if self.listening || !(self.asked_trust || sys::ax::trusted()) {
            return;
        }
        let Some(mut keys) = sys::tap::start() else {
            sys::log(format_args!("listen: the key tap was refused"));
            return;
        };
        sys::log(format_args!("listen: key tap on"));
        self.listening = true;
        sys::tap::set_letters(sys::keyboard::letters());
        self.apply_shortcut();
        self.refresh(cx);
        self.watch_front(cx);
        cx.notify();
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(told) = keys.next().await {
                let heard = this.update(cx, |c, cx| match told {
                    Told::Key(key, at) => c.key(key, at.elapsed(), cx),
                    Told::Off => c.tap_lives(cx),
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// The tap switched on again where it went off, and let go of where it cannot be. With Accessibility taken away while the app runs it hears nothing more, and the system's ⌘Tab, which was off for it, goes on again at once (`lost`): without this the Mac had neither. A tap may go on saying it is on with the grant gone, so the system is asked something too (`settle_trust`).
    fn tap_lives(&mut self, cx: &mut Context<Self>) {
        if self.listening && !sys::tap::revive() {
            self.lost(cx);
        }
    }

    /// Accessibility is gone. Settings say what is missing, and a grant given back is taken up as the first is.
    fn lost(&mut self, cx: &mut Context<Self>) {
        if !self.listening {
            return;
        }
        sys::log(format_args!("listen: the key tap is off, Accessibility was taken away"));
        // The system's first, whatever comes of the rest.
        sys::switcher::done_with();
        sys::tap::end();
        self.listening = false;
        self.was_lost = true;
        self.system_switcher_stuck = false;
        self.stop_recording(cx);
        let gone = self.switcher.cancel();
        self.effect(gone, cx);
        // A tap may go for another reason than the grant.
        self.listen_soon(cx);
        cx.notify();
    }

    /// Accessibility's list watched for the app's life. The notice comes
    /// before the change is written, so it is asked again over a few seconds.
    pub fn watch_trust(&mut self, cx: &mut Context<Self>) {
        let mut changes = sys::trust_changes();
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while changes.next().await.is_some() {
                for wait in [0, 250, 750, 1000, 2000] {
                    cx.background_executor().timer(Duration::from_millis(wait)).await;
                    if settle_trust(&this, cx).await.is_err() {
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// Another keyboard chosen: its letters may be on other keys.
    pub fn watch_keyboard(&mut self, cx: &mut Context<Self>) {
        let mut changes = sys::keyboard_changes();
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while changes.next().await.is_some() {
                if this.update(cx, |_, _| sys::tap::set_letters(sys::keyboard::letters())).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// The system's ⌘Tab taken while it is the shortcut and the keys are seen, and the system's otherwise: taken with no tap to answer it, by a reset of the shortcut with Accessibility not given, the Mac had none.
    pub fn apply_shortcut(&mut self) {
        let s = self.config.shortcut();
        sys::tap::set_shortcut(s);
        let wanted = self.listening && s.is_command_tab();
        let taken = wanted && sys::switcher::take();
        if !wanted {
            sys::switcher::done_with();
        }
        self.system_switcher_stuck = wanted && !taken;
    }

    /// ⌘Tab taken again where the tap, finding this thread hung, or a panic on another gave it back.
    fn take_again(&mut self) {
        if self.listening && !self.system_switcher_stuck && !sys::switcher::taken() && self.config.shortcut().is_command_tab() {
            sys::log(format_args!("the system's ⌘Tab taken again"));
            self.apply_shortcut();
        }
    }

    fn key(&mut self, key: Key, ago: Duration, cx: &mut Context<Self>) {
        sys::log(format_args!("key {key:?}"));
        sys::tap::heard();
        self.take_again();
        // Pressed while this thread was held, and long over: a list that comes up now, or a window that changes, is one nobody asked for. What follows it in the round finds none open.
        if ago > Duration::from_secs(1) && matches!(key, Key::Trigger { .. }) && !self.switcher.is_active() {
            return;
        }
        let effect = match key {
            Key::Trigger { back, held } => {
                self.pressed = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
                self.switcher.trigger(back, held)
            }
            Key::Step { by, held } => self.switcher.step(by, held),
            Key::Release => self.switcher.release(),
            Key::Escape => self.switcher.cancel(),
            Key::Act(what) => match self.chosen().is_some_and(|w| what.fits(&w.bundle_id, w.alone)) {
                true => self.switcher.act(what),
                false => None,
            },
            Key::Recorded { flags, key } => {
                self.recorded(flags, key, cx);
                None
            }
        };
        self.effect(effect, cx);
        if matches!(effect, Some(Effect::Redraw)) {
            // The keys have the say again, until the pointer is reached for.
            if let Some(panel) = self.panel {
                cx.defer(move |cx| {
                    let _ = panel.update(cx, |p, window, _| p.pointer_rests(window));
                });
            }
        }
    }

    fn chosen(&self) -> Option<&Win> {
        self.windows.get(self.switcher.selected()?)
    }

    pub fn hover(&mut self, i: usize, cx: &mut Context<Self>) {
        let e = self.switcher.hover(i);
        self.effect(e, cx);
    }

    pub fn click(&mut self, i: usize, cx: &mut Context<Self>) {
        let e = self.switcher.click(i);
        self.effect(e, cx);
    }

    fn effect(&mut self, effect: Option<Effect>, cx: &mut Context<Self>) {
        if let Some(e) = effect {
            sys::log(format_args!("effect {e:?} ({} rows)", self.rows.len()));
        }
        match effect {
            None => {}
            Some(Effect::Begin(round)) => self.begin(round, cx),
            Some(Effect::Show) => self.show(cx),
            Some(Effect::Redraw) => {
                self.refit(cx);
                cx.notify();
            }
            Some(Effect::Focus(i)) => {
                self.close(cx);
                if let Some(w) = self.windows.get(i).cloned() {
                    self.uses.pick(w.id, w.pid, Instant::now());
                    self.recent_apps.touch(w.pid as u32);
                    if w.pid == std::process::id() as i32 {
                        cx.defer(|cx| crate::settings::show(None, cx));
                    } else {
                        cx.background_spawn(async move { sys::focus::focus(&w) }).detach();
                    }
                }
            }
            Some(Effect::Act(what, i)) => self.act(what, i, cx),
            Some(Effect::Close) => self.close(cx),
        }
    }

    /// A letter pressed on row `i`: done off the main thread, and the list looked at again once it is, and as the app says the window or itself is gone. The rows it will take are paler until then.
    fn act(&mut self, what: Act, i: usize, cx: &mut Context<Self>) {
        let Some(w) = self.windows.get(i).cloned() else { return };
        match what {
            Act::Quit => {
                self.asked.extend(self.windows.iter().filter(|o| o.pid == w.pid).map(|o| o.is));
                // One with no window goes when it is gone.
                if !w.alone {
                    self.quitting.insert(w.pid);
                }
            }
            Act::Close => {
                self.asked.insert(w.is);
            }
            Act::Hide | Act::Minimize => {}
        }
        cx.notify();
        if w.pid == std::process::id() as i32 {
            cx.defer(move |cx| crate::settings::act(what, cx));
            return;
        }
        let done = cx.background_spawn(async move {
            let watch = w.element.as_ref().filter(|_| matches!(what, Act::Close | Act::Minimize)).and_then(|window| sys::ax::Watch::on(w.pid, window, sys::changed));
            sys::act::act(what, &w);
            watch
        });
        cx.spawn(async move |this, cx| {
            let watch = done.await;
            let _ = this.update(cx, |c, cx| {
                if c.switcher.is_active() {
                    c.watched.extend(watch);
                }
                c.look_anew(cx);
            });
        })
        .detach();
    }

    /// What the system and the watched windows tell of while the list is up.
    pub fn watch_changes(&mut self, cx: &mut Context<Self>) {
        let mut changes = sys::changes();
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while changes.next().await.is_some() {
                if this.update(cx, |c, cx| c.look_anew(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// The list looked at again while it is up, one look at a time.
    pub fn look_anew(&mut self, cx: &mut Context<Self>) {
        if !self.switcher.is_shown() {
            return;
        }
        if self.looking {
            self.look_again = true;
            return;
        }
        self.looking = true;
        let round = self.switcher.round();
        let here = self.here(cx);
        let held = self.windows.iter().filter_map(|w| w.id).collect();
        let listing = self.look(held, None, cx);
        cx.spawn(async move |this, cx| {
            let mut look = listing.await;
            let _ = this.update(cx, |c, cx| {
                c.looking = false;
                c.looked(&mut look, &here);
                c.listed(round, look.windows, &look.apps, &look.stack, &look.elsewhere, &here, true, cx);
                if std::mem::take(&mut c.look_again) {
                    c.look_anew(cx);
                }
            });
        })
        .detach();
    }

    /// The app in front and Tabflip's own window, asked on the main thread.
    fn here(&self, cx: &App) -> Here {
        Here { front: self.uses.front(sys::windows::front(), Instant::now()), own: crate::settings::as_row(cx) }
    }

    /// A round begins: the delay before the list shows starts, from the press itself. The windows last looked at are listed as soon as the window server says which are still on screen, and a fresh look, taken off the main thread, replaces them: an app slow to answer never keeps the list from showing. The window in front is noted as the latest used when the look comes back; until then it is the one last heard to have the keyboard, or the one on top of its app's.
    fn begin(&mut self, round: u64, cx: &mut Context<Self>) {
        self.ready_panel(cx);
        self.asked.clear();
        self.quitting.clear();
        self.look_again = false;
        self.watch_front(cx);
        let here = self.here(cx);
        let (seen, stack) = futures::channel::oneshot::channel();
        let listing = self.look(Vec::new(), Some(seen), cx);
        cx.spawn(async move |this, cx| {
            if let Ok((stack, elsewhere)) = stack.await {
                let _ = this.update(cx, |c, cx| c.remembered(round, &stack, &elsewhere, &here, cx));
            }
            let mut look = listing.await;
            let _ = this.update(cx, |c, cx| {
                c.looked(&mut look, &here);
                c.listed(round, look.windows, &look.apps, &look.stack, &look.elsewhere, &here, true, cx);
            });
        })
        .detach();
        let delay = Duration::from_millis(self.config.appear_delay_ms()).saturating_sub(self.pressed.elapsed());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |c, cx| {
                let e = c.switcher.delay_passed(round);
                c.effect(e, cx);
            });
        })
        .detach();
    }

    /// The windows of the last look, those still on screen or put away, of the apps still running. Not where the app in front is one that look did not have, opened since: with no row for where the person is, the count of the steps would begin at the next one (`Switcher::enter`), and a quick press go nowhere. One left out of the list has no row in any look.
    fn remembered(&mut self, round: u64, stack: &[u32], elsewhere: &[u32], here: &Here, cx: &mut Context<Self>) {
        if self.known.is_empty() || self.switcher.is_fresh() {
            return;
        }
        let apps: Vec<Running> = self.known_apps.iter().filter(|a| !self.config.leaves_out(&a.bundle_id) && sys::windows::runs(a.pid)).cloned().collect();
        let running: HashSet<i32> = apps.iter().map(|a| a.pid).collect();
        let has_row = |pid| running.contains(&pid) || here.own.as_ref().is_some_and(|w| w.pid == pid);
        if here.front.is_some_and(|pid| !has_row(pid) && !sys::windows::bundle_id(pid).is_some_and(|id| self.config.leaves_out(&id))) {
            return;
        }
        let known = self.known.iter().filter(|w| running.contains(&w.pid) && (w.minimized || w.app_hidden || w.id.is_some_and(|n| stack.contains(&n)))).cloned().collect();
        self.listed(round, known, &apps, stack, elsewhere, here, false, cx);
    }

    /// The apps, their windows, the on-screen stack and the window in front, read off the main thread, ahead of what else waits there: the person's finger is on the key. The stack, in first, goes to `seen` at once, with the windows used that are on another desktop.
    fn look(&mut self, held: Vec<u32>, seen: Option<futures::channel::oneshot::Sender<(Vec<u32>, Vec<u32>)>>, cx: &mut Context<Self>) -> Task<Look> {
        let left_out = self.config.left_out.clone();
        let uses = self.uses.clone();
        let ask = self.ask();
        cx.background_executor().spawn_with_priority(Priority::High, async move {
            let started = std::time::Instant::now();
            let (apps, focused, stack, elsewhere) = std::thread::scope(|scope| {
                let apps = scope.spawn(|| {
                    sys::windows::waited_for();
                    sys::windows::apps()
                });
                let focused = scope.spawn(sys::windows::focused);
                let stack = sys::windows::on_screen();
                let elsewhere = sys::private::on_a_desktop(&uses.out_of_sight(&stack, ELSEWHERE));
                if let Some(seen) = seen {
                    let _ = seen.send((stack.clone(), elsewhere.clone()));
                }
                let mut apps = apps.join().unwrap_or_default();
                apps.retain(|a| !left_out.contains(&a.bundle_id));
                (apps, focused.join().ok().flatten(), stack, elsewhere)
            });
            let (windows, silent) = sys::windows::list(&apps, &stack, &held);
            sys::log(format_args!("looked: {} apps, {} on screen, {} windows, {} silent in {:?}", apps.len(), stack.len(), windows.len(), silent.len(), started.elapsed()));
            Look { apps, windows, stack, focused, ask, elsewhere, silent, held }
        })
    }

    /// What a look found, kept for the next round: the windows, the one in front as the latest used, and the apps' icons, each drawn once when its app is first seen and dropped when it is gone.
    fn looked(&mut self, look: &mut Look, here: &Here) {
        // An app that did not answer has the windows it had: those still on screen or put away, and those in a list that is up, one of which may be on its way into the Dock.
        let had = self.known.iter().filter(|w| look.silent.contains(&w.pid) && (w.minimized || w.app_hidden || w.id.is_some_and(|n| look.stack.contains(&n) || look.held.contains(&n))));
        look.windows.extend(had.cloned());
        self.has_keyboard(look.ask, look.focused);
        self.known = look.windows.clone();
        self.known_apps = look.apps.clone();
        let running: HashSet<i32> = look.apps.iter().map(|a| a.pid).chain(here.own.as_ref().map(|w| w.pid)).collect();
        self.icons.retain(|pid, _| running.contains(pid));
        for pid in running {
            self.icon(pid);
        }
    }

    /// A look outside a round, when the tap starts, so the first round has windows to show at once. Later rounds remember the last round's look.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if !self.listening {
            return;
        }
        let here = self.here(cx);
        let listing = self.look(Vec::new(), None, cx);
        cx.spawn(async move |this, cx| {
            let mut look = listing.await;
            let _ = this.update(cx, |c, _| c.looked(&mut look, &here));
        })
        .detach();
    }

    /// The round's windows with the apps that have none, put in order and labeled: the round's own look when `fresh`, else the ones remembered from the last, which can be shown but not picked from (`Switcher::remembered`). A look taken again while the list is up leaves what stays in its place (`order::steady`), and what went is handed to the panel to go in motion.
    fn listed(&mut self, round: u64, mut rows: Vec<Win>, apps: &[Running], stack: &[u32], elsewhere: &[u32], here: &Here, fresh: bool, cx: &mut Context<Self>) {
        if round != self.switcher.round() || !self.switcher.is_active() {
            return;
        }
        rows.extend(here.own.clone());
        let with: HashSet<i32> = rows.iter().map(|w| w.pid).collect();
        rows.extend(apps.iter().filter(|a| !with.contains(&a.pid) && !self.quitting.contains(&a.pid)).map(Win::alone));
        // A window an app lists twice is one row.
        let mut seen = HashSet::new();
        rows.retain(|w| seen.insert(w.is));
        let again = self.switcher.is_fresh();
        let (ix, inside) = if again {
            (order::steady(&self.windows.iter().map(|w| w.is).collect::<Vec<_>>(), &rows.iter().map(|w| w.is).collect::<Vec<_>>()), true)
        } else {
            order::order(&rows, Win::place, Used { stack, windows: &self.uses, apps: &self.recent_apps, elsewhere, front: here.front })
        };
        let ordered: Vec<Win> = ix.into_iter().map(|i| rows[i].clone()).collect();
        // The one selected in the list being replaced stays selected; gone, the one that takes its place is, or the last.
        let was = self.switcher.selected();
        let now = was.and_then(|i| Some((i, self.windows.get(i)?.is))).and_then(|(i, is)| match ordered.iter().position(|w| w.is == is) {
            None if again => ordered.len().checked_sub(1).map(|last| i.min(last)),
            at => at,
        });
        let titled: Vec<Titled> = ordered.iter().map(|w| Titled { app_name: &w.app_name, bundle_id: &w.bundle_id, title: &w.title }).collect();
        let labels = label::labels(&titled);
        let drawn: Vec<Row> = ordered.iter().zip(labels).map(|(w, label)| Row { is: w.is, label: label.into(), app: w.app_name.clone().into(), icon: self.icon(w.pid), alone: w.alone }).collect();
        let before = std::mem::replace(&mut self.rows, Rc::new(drawn));
        self.windows = ordered;
        if again {
            self.went(&before);
        }
        let e = if fresh { self.switcher.listed(round, self.windows.len(), inside) } else { self.switcher.remembered(round, self.windows.len(), inside) };
        if let Some(i) = now {
            self.switcher.keep(i);
        }
        self.effect(e, cx);
    }

    /// The rows of `before` that are no more, kept among the others for the moment of their going.
    fn went(&mut self, before: &[Row]) {
        let still: HashSet<Is> = self.rows.iter().map(|r| r.is).collect();
        if before.iter().all(|r| still.contains(&r.is)) {
            return;
        }
        let there: HashSet<Is> = before.iter().map(|r| r.is).collect();
        let new = |is: &Is| self.rows.iter().find(|r| r.is == *is).cloned();
        let kept = before.iter().map(|r| new(&r.is).map_or_else(|| (r.clone(), true), |r| (r, false)));
        let rows = kept.chain(self.rows.iter().filter(|r| !there.contains(&r.is)).map(|r| (r.clone(), false))).collect();
        self.going = Going { serial: self.going.serial + 1, rows: Rc::new(rows) };
    }

    fn icon(&mut self, pid: i32) -> Option<Arc<Image>> {
        self.icons.entry(pid).or_insert_with(|| sys::windows::icon_png(pid, 32.).map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png)))).clone()
    }

    /// The panel on screen, clear, while the round's delay runs (`Panel::ready`).
    fn ready_panel(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.panel else { return };
        cx.defer(move |cx| {
            let _ = panel.update(cx, |p, window, _| p.ready(window));
        });
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(panel) = self.panel else { return };
        let rows = self.rows.len();
        // Deferred, as is putting it away: a click on the panel arrives
        // while its window is busy with the click.
        cx.defer(move |cx| {
            let _ = panel.update(cx, |p, window, cx| p.appear(rows, window, cx));
        });
    }

    /// The panel's room for the rows there are now.
    fn refit(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.panel else { return };
        let rows = self.rows.len();
        cx.defer(move |cx| {
            let _ = panel.update(cx, |p, window, cx| p.refit(rows, window, cx));
        });
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        sys::tap::closed();
        self.watched.clear();
        cx.notify();
        if let Some(panel) = self.panel {
            cx.defer(move |cx| {
                let _ = panel.update(cx, |p, window, cx| p.leave(window, cx));
            });
        }
    }

    /// Each time another app comes forward, its window in front is noted as just used, so a window put away later keeps its place among the recent. One question to one app, off the main thread: the windows themselves are looked at only when a round begins, since a look asks every app and each must answer, and a round's own look is in before the list shows or a quick press picks.
    pub fn app_activated(&mut self, cx: &mut Context<Self>) {
        // The day's check for a newer version, by a moment that comes many times a day and needs no clock.
        self.check_updates(true, cx);
        if !self.listening {
            return;
        }
        self.take_again();
        if let Some(pid) = sys::windows::front() {
            self.recent_apps.touch(pid as u32);
        }
        self.ask_keyboard(cx);
        self.watch_front(cx);
    }

    /// A question of which window has the keyboard, by its number.
    fn ask(&mut self) -> u64 {
        self.asks += 1;
        self.asks
    }

    /// The answer: the window is the latest used, unless a later question was answered first.
    fn has_keyboard(&mut self, ask: u64, focused: Option<(u32, i32)>) {
        if ask < self.heard {
            return;
        }
        self.heard = ask;
        if let Some((id, app)) = focused {
            self.uses.seen(id, app, Instant::now());
        }
    }

    fn ask_keyboard(&mut self, cx: &mut Context<Self>) {
        let ask = self.ask();
        let asked = cx.background_spawn(async { sys::windows::focused() });
        cx.spawn(async move |this, cx| {
            let focused = asked.await;
            let _ = this.update(cx, |c, _| c.has_keyboard(ask, focused));
        })
        .detach();
    }

    /// The app in front says when another of its windows takes the keyboard, by a click or its own ⌘`: no app comes forward then, and the window left would be nowhere in the order. The one before is let go of. An app that is still starting hears of no watch, and is asked again as a round begins.
    fn watch_front(&mut self, cx: &mut Context<Self>) {
        // A probe copy leaves the person's apps alone.
        if sys::switcher::lets_be() {
            return;
        }
        let front = sys::windows::front().filter(|pid| *pid != std::process::id() as i32);
        if self.front_watch.as_ref().map(|w| w.0) == front {
            return;
        }
        self.front_watch = None;
        let Some(pid) = front else { return };
        let watch = cx.background_spawn(async move { sys::ax::Watch::focus(pid, sys::focus_changed) });
        cx.spawn(async move |this, cx| {
            let watch = watch.await;
            let _ = this.update(cx, |c, _| {
                if sys::windows::front() == Some(pid) {
                    c.front_watch = watch.map(|w| (pid, w));
                }
            });
        })
        .detach();
    }

    /// What it says, for the app's life.
    pub fn watch_focus(&mut self, cx: &mut Context<Self>) {
        let mut focuses = sys::focuses();
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while focuses.next().await.is_some() {
                if this.update(cx, |c, cx| c.ask_keyboard(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// `TABFLIP_SHOT`: the list as it shows for a few windows, with no
    /// Accessibility needed, for a picture of the panel.
    pub fn demo(&mut self, cx: &mut Context<Self>) {
        const SAMPLES: [(&str, &str, &str); 6] = [
            ("com.google.Chrome", "Google Chrome", "Inbox (3) - john@gmail.com - Gmail"),
            ("com.google.Chrome", "Google Chrome", "(2) Facebook"),
            ("dev.zed.Zed", "Zed", "tabflip — main.rs"),
            ("com.apple.finder", "Finder", "Downloads"),
            ("com.apple.Terminal", "Terminal", "jhelvy — -zsh — 80×24"),
            ("com.apple.Safari", "Safari", "Pull requests · rust-lang/rust"),
        ];
        let apps = sys::windows::apps();
        let mut samples: Vec<(&str, &str, &str, bool)> = SAMPLES.iter().map(|(bundle, app, title)| (*bundle, *app, *title, false)).collect();
        samples.extend([("com.apple.mail", "Mail", "", true), ("com.apple.Music", "Music", "", true)]);
        // `TABFLIP_ROWS`: that many, the samples over and over.
        if let Some(n) = std::env::var("TABFLIP_ROWS").ok().and_then(|n| n.parse().ok()) {
            samples = samples.iter().filter(|s| n > 8 || !s.3).cycle().take(n).copied().collect();
        }
        let titled: Vec<Titled> = samples.iter().map(|(bundle_id, app_name, title, _)| Titled { app_name, bundle_id, title }).collect();
        let labels = label::labels(&titled);
        let rows = samples
            .iter()
            .enumerate()
            .zip(labels)
            .map(|((n, (bundle, app, _, alone)), label)| {
                let icon = match apps.iter().find(|a| a.bundle_id == *bundle) {
                    Some(a) => self.icon(a.pid),
                    None => sys::windows::bundle_icon_png(bundle, 32.).map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png))),
                };
                Row { is: Is::Window(n as u32), label: label.into(), app: (*app).into(), icon, alone: *alone }
            })
            .collect();
        self.rows = Rc::new(rows);
        // As a press of the shortcut plays it: the panel readied, the list shown once the delay has passed.
        let round = self.switcher.round() + 1;
        self.switcher.trigger(false, false);
        self.switcher.listed(round, self.rows.len(), true);
        self.ready_panel(cx);
        let delay = Duration::from_millis(self.config.appear_delay_ms());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |c, cx| {
                let e = c.switcher.delay_passed(round);
                c.effect(e, cx);
            });
        })
        .detach();
    }

    /// `TABFLIP_DEMO_LOOP`: a row down, as Tab does.
    pub fn demo_step(&mut self, cx: &mut Context<Self>) {
        let e = self.switcher.step(1, false);
        self.effect(e, cx);
    }

    /// The chosen sample gone, as W takes a window (`TABFLIP_GO`, `gone`).
    pub fn demo_gone(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.switcher.selected() else { return };
        let before = self.rows.clone();
        self.rows = Rc::new(before.iter().enumerate().filter(|(n, _)| *n != i).map(|(_, r)| r.clone()).collect());
        self.went(&before);
        let e = self.switcher.listed(self.switcher.round(), self.rows.len(), true);
        self.switcher.keep(i.min(self.rows.len().saturating_sub(1)));
        self.effect(e, cx);
    }

    /// The chosen sample asked to go, and its app not letting it yet.
    pub fn demo_asked(&mut self, cx: &mut Context<Self>) {
        self.asked.extend(self.switcher.selected().and_then(|i| self.rows.get(i)).map(|r| r.is));
        cx.notify();
    }

    /// A key as the tap tells of one: what a round is tried by, on the windows `TABFLIP_ONLY` names.
    pub fn press(&mut self, key: Key, cx: &mut Context<Self>) {
        self.key(key, Duration::ZERO, cx);
    }

    /// The rows as they stand, for a probe to print.
    pub fn told(&self) -> String {
        let rows = self.rows.iter().zip(&self.windows).enumerate().map(|(i, (r, w))| format!("{}{}{}{}{}", if self.switcher.selected() == Some(i) { ">" } else { " " }, r.label, if w.alone { " (alone)" } else { "" }, if w.minimized { " (minimized)" } else { "" }, if w.app_hidden { " (hidden)" } else { "" })).collect::<Vec<_>>();
        format!("{} [{}]", if self.switcher.is_shown() { "shown" } else if self.switcher.is_active() { "open" } else { "closed" }, rows.join(" |"))
    }

    pub fn demo_close(&mut self, cx: &mut Context<Self>) {
        let e = self.switcher.cancel();
        self.effect(e, cx);
    }

    pub fn panel(&self) -> Option<WindowHandle<Panel>> {
        self.panel
    }

    // Settings.

    pub fn start_recording(&mut self, cx: &mut Context<Self>) {
        if !self.listening {
            return;
        }
        self.recording = true;
        self.record_error = None;
        sys::tap::set_recording(true);
        cx.notify();
    }

    pub fn stop_recording(&mut self, cx: &mut Context<Self>) {
        if !self.recording {
            return;
        }
        self.recording = false;
        self.record_error = None;
        sys::tap::set_recording(false);
        cx.notify();
    }

    fn recorded(&mut self, flags: u64, key: u16, cx: &mut Context<Self>) {
        if !self.recording {
            return;
        }
        // Esc alone gives up.
        if key == tabflip_core::shortcut::ESCAPE && flags == 0 {
            self.stop_recording(cx);
            return;
        }
        match Shortcut::new(flags, key) {
            Ok(s) => {
                self.set_shortcut(s, cx);
                self.stop_recording(cx);
            }
            Err(e) => {
                self.record_error = Some(e);
                cx.notify();
            }
        }
    }

    pub fn set_size(&mut self, size: tabflip_core::look::Size, cx: &mut Context<Self>) {
        self.config.set_size(size);
        self.save(cx);
    }

    /// A preset's name or a hex color; false, and nothing kept, for
    /// anything else.
    pub fn set_highlight(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if !self.config.set_highlight(text) {
            return false;
        }
        self.save(cx);
        true
    }

    /// An app left out of the list, or put back.
    pub fn leave_out(&mut self, bundle_id: &str, out: bool, cx: &mut Context<Self>) {
        self.config.leave_out(bundle_id, out);
        self.save(cx);
    }

    /// Show or hide the item in the menu bar.
    pub fn set_menu_bar_icon(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.menu_bar_icon = on;
        sys::status_item::set(self.config.menu_bar_swap, on);
        self.save(cx);
    }

    /// The item's clicks swapped: the menu on a left click, Settings on
    /// a right one.
    pub fn set_menu_bar_swap(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.menu_bar_swap = on;
        sys::status_item::set(on, self.config.menu_bar_icon);
        self.save(cx);
    }

    /// The window's language set to `choice` (`system`, or a code of
    /// `i18n::CHOICES`), at once: the words, the menu bar's menu, the
    /// app's menu, and the app's own language in the system's eyes.
    pub fn set_language(&mut self, choice: &str, cx: &mut Context<Self>) {
        let choice = if choice == "system" || crate::i18n::CHOICES.iter().any(|(c, _, _)| *c == choice) { choice.to_string() } else { "system".to_string() };
        sys::set_own_language((choice != "system").then_some(choice.as_str()));
        crate::i18n::set(&choice);
        self.name_menu();
        crate::set_menus(cx);
        self.config.language = choice;
        self.lang_at = Some(Instant::now());
        self.save(cx);
    }

    /// The menu bar item's lines named: the language changed, or a newer version waits.
    pub fn name_menu(&self) {
        sys::status_item::retitle(&crate::menu_lines(self.update.available.as_deref()));
    }

    /// Allow pressed: the first time in a launch, the entry the system
    /// keeps for Tabflip is forgotten (an entry made for a copy signed
    /// otherwise shows as on and counts for nothing; `sys::forget_trust`)
    /// and the system's own question asked, which puts Tabflip in the
    /// list afresh and offers to open it; after that, Privacy & Security
    /// itself, since the system asks only once in an app's life.
    pub fn ask_trust(&mut self, cx: &mut Context<Self>) {
        if self.asked_trust {
            self.open(sys::ACCESSIBILITY_SETTINGS_URL, cx);
        } else {
            sys::forget_trust();
            sys::ax::ask_trust();
            self.asked_trust = true;
        }
        self.listen_soon(cx);
        cx.notify();
    }

    /// The tap tried again over the next few seconds: the system's notice
    /// of a change to Accessibility's list comes a moment before the
    /// change is written, and it can refuse a new tap for a moment after
    /// a grant. Run at each notice, at Allow, and when Settings come back
    /// in front.
    pub fn listen_soon(&mut self, cx: &mut Context<Self>) {
        if self.listening {
            return;
        }
        cx.spawn(async move |this, cx| {
            for _ in 0..20 {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if settle_trust(&this, cx).await.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn set_check_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.check_updates = on;
        self.save(cx);
        if on {
            self.check_updates(true, cx);
        }
    }

    /// Ask GitHub for the newest release, off the main thread. An
    /// automatic check runs once a day, and only while it is switched on;
    /// one that failed is tried again an hour on. One asked for by the
    /// button always runs.
    pub fn check_updates(&mut self, automatic: bool, cx: &mut Context<Self>) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let lately = self.update.tried.is_some_and(|at| at.elapsed() < Duration::from_secs(3600));
        if self.update.checking || self.update.installing || (automatic && (lately || !(self.config.check_updates && update::due(self.config.last_update_check, now)))) {
            return;
        }
        self.update.tried = Some(Instant::now());
        self.update.checking = true;
        self.update.answered = false;
        self.update.said.set(Said::New);
        cx.notify();
        let task = cx.background_executor().spawn(async { update::latest() });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |c, cx| {
                c.update.checking = false;
                c.update.answered = !automatic;
                match found {
                    Ok(latest) => {
                        c.update.failed = None;
                        c.update.available = latest.filter(|v| update::is_newer(v, update::current_version()));
                        c.name_menu();
                        c.config.last_update_check = now;
                        c.config.latest = c.update.available.clone().unwrap_or_default();
                        c.save(cx);
                    }
                    Err(e) => {
                        sys::log(format_args!("update check: {e}"));
                        c.update.failed = Some(e);
                    }
                }
                c.update.said.set(Said::New);
                cx.notify();
            });
        })
        .detach();
    }

    /// Fetch the newer version's disk image and put it in place, on a
    /// thread, reporting as it goes. Ends in a relaunch or a failure.
    pub fn install_update_now(&mut self, cx: &mut Context<Self>) {
        let Some(version) = self.update.available.clone() else { return };
        if self.update.installing {
            return;
        }
        self.update.installing = true;
        self.update.install_error.clear();
        self.update.progress = Some((0, None));
        self.update.said.set(Said::New);
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let progress = |done: u64, total: Option<u64>| {
                let _ = tx.unbounded_send(UpdateEvent::Downloading { done, total });
            };
            let file = match update::download(&version, &progress) {
                Ok(f) => f,
                Err(e) => {
                    let _ = tx.unbounded_send(UpdateEvent::Failed(e));
                    return;
                }
            };
            let _ = tx.unbounded_send(UpdateEvent::Installing);
            let _ = tx.unbounded_send(match update::install(&file) {
                Ok(()) => UpdateEvent::Relaunch,
                Err(e) => UpdateEvent::Failed(e),
            });
        });
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while let Some(ev) = rx.next().await {
                if this.update(cx, |this, cx| this.on_update(ev, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn on_update(&mut self, ev: UpdateEvent, cx: &mut Context<Self>) {
        match ev {
            UpdateEvent::Downloading { done, total } => self.update.progress = Some((done, total)),
            UpdateEvent::Installing => self.update.progress = None,
            // The new app is in place and starts once this one has left.
            UpdateEvent::Relaunch => cx.quit(),
            UpdateEvent::Failed(e) => {
                sys::log(format_args!("update: {e}"));
                self.update.installing = false;
                self.update.progress = None;
                self.update.install_error = e;
            }
        }
        // What the note beside Updates says changed: it stands its time
        // again from when it is drawn.
        self.update.said.set(Said::New);
        cx.notify();
    }

    /// The settings written, and one that could not be said so: the choice holds while Tabflip runs and is gone after.
    fn save(&mut self, cx: &mut Context<Self>) {
        if let Err(e) = self.config.save() {
            eprintln!("tabflip: could not save settings: {e}");
            self.say(tf("The settings could not be written: {e}", &[("e", &e)]), cx);
        }
        cx.notify();
    }

    /// Something said over the page in Settings for a while.
    pub fn say(&mut self, words: String, cx: &mut Context<Self>) {
        self.notice = Some(Notice { words: words.into(), said: Default::default() });
        cx.notify();
    }

    /// A page or a place of the system's opened, or a word where nothing takes it.
    pub fn open(&mut self, url: &str, cx: &mut Context<Self>) {
        if !sys::open_url(url) {
            self.say(tf("No app on this computer opens {what}", &[("what", &url)]), cx);
        }
    }

    pub fn set_shortcut(&mut self, s: Shortcut, cx: &mut Context<Self>) {
        self.config.set_shortcut(s);
        self.save(cx);
        self.apply_shortcut();
    }
}

/// Whether keys are seen, brought in line with the grant there is now: the tap let go of where the grant is gone, and tried where there is none. Once a grant has been taken away, a new tap is held to the same question as the old, or one that hears nothing would keep the Mac's ⌘Tab.
async fn settle_trust(this: &WeakEntity<Controller>, cx: &mut AsyncApp) -> Result<bool> {
    let (listening, was_lost) = this.update(cx, |c, cx| {
        c.tap_lives(cx);
        (c.listening, c.was_lost)
    })?;
    if (listening || was_lost) && cx.background_spawn(async { sys::ax::refused() }).await {
        this.update(cx, |c, cx| c.lost(cx))?;
        return Ok(false);
    }
    this.update(cx, |c, cx| {
        c.listen(cx);
        c.listening
    })
}
