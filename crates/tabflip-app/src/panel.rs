//! The list: a small stack of rows, each an app's icon, a word or two for
//! the window and the app's name, dim; an app with no window is its name
//! alone, dim. It is a window of its own that is kept for the app's life,
//! put away between rounds, and never takes the keyboard: the tap brings the
//! keys.
//!
//! It fades in where it is and slides its highlight from row to row, each by
//! where the clock stands. On the way out it fades over the window just
//! picked, and is put away once a fully clear frame has been drawn, so the
//! next round never shows the last one's rows for a frame. A row that goes
//! while the list is up (a window closed from it) shrinks and fades, and
//! those under it rise into its place.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::scroll::ScrollableElement as _;

use tabflip_core::pointer::Pointer;

use crate::controller::{self, Controller, Row};
use crate::scroll::{self, Scrollers};
use crate::sys::windows::Is;
use crate::widgets::{self, mix, next_frame, run, Glide, Motion, FOLD_ANIM};

// The measures at Small; Medium and Large scale every one of them
// (`look::Size::scale`). The margin, room for the shadow, does not scale.
pub const ROW_H: f32 = 30.;
pub const WIDTH: f32 = 300.;
pub const PAD: f32 = 6.;
/// Room around the stack for its shadow.
const MARGIN: f32 = 24.;
const ENTER: Duration = Duration::from_millis(110);
const LEAVE: Duration = Duration::from_millis(110);
const SLIDE: Duration = Duration::from_millis(150);
/// The stack's hairline edge, on each side. It is inside the stack's
/// box, so the rows' room is the stack less its padding and its edge: a
/// height that left it out made the rows 2 points taller than their
/// scroller, and each move to the first or last row scrolled the whole
/// list by that much.
pub const EDGE: f32 = 1.;
/// How strong a row stands that was asked to go and has not gone.
const ASKED: f32 = 0.45;

pub struct Panel {
    controller: Entity<Controller>,
    shown: Instant,
    leaving: Option<Instant>,
    /// Counted at each readying and showing, so a put-away from an earlier round does not hide a later one.
    turn: u64,
    /// The row the highlight is on, where it was drawn last, and how far it
    /// still is from that row: a slide cut short by the next key goes on
    /// from there.
    on: Option<Is>,
    at: f32,
    off: Glide,
    /// The rows that went, by the count of their going, and how much of them is left.
    went: u32,
    left: Glide,
    /// What was drawn last, for the list to go as it was: the next round's
    /// rows may be in before it has gone.
    seen: Drawn,
    motion: Motion,
    /// Whether the pointer has been reached for, or only lies where the list came up.
    pointer: Pointer,
    scroll: ScrollHandle,
    scrollers: Rc<Scrollers>,
    /// The size the list was shown at: kept for the round, so a change in
    /// Settings takes effect from the next one. And how many rows it has room for.
    scale: f32,
    room: usize,
}

/// The rows, whether each is on its way out, and the one chosen.
#[derive(Clone, Default)]
struct Drawn {
    rows: Rc<Vec<Row>>,
    going: Option<Rc<Vec<(Row, bool)>>>,
    selected: Option<usize>,
}

/// A row as it is drawn: which it is of those that stay, its top and its height.
struct Line<'a> {
    row: &'a Row,
    ix: Option<usize>,
    top: f32,
    high: f32,
}

impl Drawn {
    /// Every row with its place, `left` of those on their way out.
    fn lines(&self, row_h: f32, left: f32) -> Vec<Line<'_>> {
        let (mut top, mut ix) = (0., 0);
        let mut line = |row, going: bool| {
            let high = if going { row_h * left } else { row_h };
            let line = Line { row, ix: (!going).then_some(ix), top, high };
            top += high;
            ix += usize::from(!going);
            line
        };
        match &self.going {
            Some(all) => all.iter().map(|(row, going)| line(row, *going)).collect(),
            None => self.rows.iter().map(|row| line(row, false)).collect(),
        }
    }
}

pub fn open(controller: Entity<Controller>, cx: &mut App) -> Option<WindowHandle<Panel>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(WIDTH + 2. * (MARGIN + EDGE)), px(ROW_H + 2. * (PAD + MARGIN + EDGE))));
    cx.open_window_sync(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            // gpui holds an inactive window's animations to 30 frames a
            // second to save energy. The list never activates (the app in
            // front keeps the keyboard) and moves only while it shows, so
            // it is let run at the display's rate: at 30 the slide was a
            // jump with one smeared frame.
            inactive_frame_interval: None,
            ..Default::default()
        },
        |_, cx| {
            let now = Instant::now() - LEAVE * 2;
            cx.new(|cx| {
                // Drawn again for a change only while it is on screen: put away, it has nothing to show, and a change in Settings would draw it for no one.
                cx.observe(&controller, |p: &mut Panel, _, cx| {
                    if !p.put_away() {
                        cx.notify();
                    }
                })
                .detach();
                Panel {
                    controller,
                    shown: now,
                    leaving: Some(now),
                    turn: 0,
                    on: None,
                    at: 0.,
                    off: Glide::rest(0., SLIDE),
                    went: 0,
                    left: Glide::rest(0., FOLD_ANIM),
                    seen: Drawn::default(),
                    motion: Motion::default(),
                    pointer: Pointer::default(),
                    scroll: ScrollHandle::new(),
                    scrollers: Rc::default(),
                    scale: 1.,
                    room: 1,
                }
            })
        },
    )
    .ok()
}

impl Panel {
    /// A round began: the window goes on screen at once, still clear and letting the pointer through, so it is drawing by the time the list is due. gpui starts a window's frames only once the system reports it visible, tens of milliseconds after it is put on screen; ordered front at the showing, the list came up that much late at every round. A round that picks before the list is due puts it away again (`leave`).
    pub fn ready(&mut self, window: &mut Window) {
        self.turn += 1;
        crate::sys::ready_panel(window);
    }

    fn high(&self, rows: usize) -> f32 {
        rows as f32 * ROW_H * self.scale + 2. * (PAD * self.scale + MARGIN + EDGE)
    }

    /// The most rows in sight at once: seven tenths of the screen.
    fn most(&self) -> usize {
        ((crate::sys::screen_height() as f32 * 0.7 - 2. * PAD * self.scale) / (ROW_H * self.scale)).floor().max(1.) as usize
    }

    /// Shown for a round with `rows` rows, sized to them.
    pub fn appear(&mut self, rows: usize, window: &mut Window, cx: &mut Context<Self>) {
        let c = self.controller.read(cx);
        self.scale = c.config.size().scale();
        self.went = c.going.serial;
        self.room = rows.clamp(1, self.most());
        let height = self.high(self.room);
        self.turn += 1;
        self.shown = Instant::now();
        self.leaving = None;
        self.on = None;
        self.left = Glide::rest(0., FOLD_ANIM);
        self.motion = Motion::default();
        // From the top, whatever the last round left.
        self.scroll.set_offset(point(px(0.), px(0.)));
        crate::sys::show_panel(window, (WIDTH * self.scale + 2. * (MARGIN + EDGE)) as f64, height as f64);
        // gpui hears of a resize through an update of this window, which
        // is the one being updated now, so it would never hear of it: the
        // list would be drawn at the size it was opened with, one row.
        window.bounds_changed(cx);
        self.pointer_rests(window);
        crate::sys::log(format_args!("panel shown, {rows} rows, {height} high"));
        cx.notify();
    }

    /// The keys have the say from here: the list came up, or one moved the choice.
    pub fn pointer_rests(&mut self, window: &Window) {
        self.pointer.rests(crate::sys::pointer_in(window));
    }

    /// The window's room for the rows there are now, its top staying where it is: at once for more of them, and once the ones that went have gone for fewer.
    pub fn refit(&mut self, rows: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaving.is_some() {
            return;
        }
        // The foot of the screen is not passed, nor the most a list is.
        let under = ((crate::sys::room_under(window) as f32 - 2. * (MARGIN + PAD * self.scale + EDGE)) / (ROW_H * self.scale)).floor().max(1.) as usize;
        let room = rows.clamp(1, self.most().min(under).max(self.room));
        if room > self.room {
            self.room = room;
            crate::sys::resize_panel(window, self.high(room) as f64);
            window.bounds_changed(cx);
            cx.notify();
        } else if room < self.room {
            let turn = self.turn;
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(FOLD_ANIM + Duration::from_millis(30)).await;
                let _ = this.update_in(cx, |p, window, cx| {
                    let rows = p.controller.read(cx).rows.len();
                    if p.turn == turn && p.leaving.is_none() && rows.max(1) < p.room {
                        p.room = rows.max(1);
                        crate::sys::resize_panel(window, p.high(p.room) as f64);
                        window.bounds_changed(cx);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// Gone from the screen: its fade out is over, or it never came in.
    fn put_away(&self) -> bool {
        self.leaving.is_some_and(|at| !run(at, LEAVE).1)
    }

    /// The round is over: a list that showed fades out and is put away once a clear frame is drawn; one only readied, clear already, is put away once any fade of the round before is over.
    pub fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let after = LEAVE + Duration::from_millis(50);
        let wait = match self.leaving {
            None => {
                self.leaving = Some(Instant::now());
                cx.notify();
                after
            }
            Some(at) => after.saturating_sub(at.elapsed()),
        };
        let turn = self.turn;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update_in(cx, |p, window, _| {
                if p.turn == turn && p.leaving.is_some() {
                    crate::sys::hide_panel(window);
                }
            });
        })
        .detach();
    }

    /// The highlight's top at this frame, on its way to the chosen row. It sets off from where it was drawn last. With rows going from under it, it keeps their pace: the row that takes its place rises to it, and it stands still.
    fn plate(&mut self, on: Is, top: f32) -> f32 {
        if self.on != Some(on) {
            self.off = match self.on {
                None => Glide::rest(0., SLIDE),
                Some(_) if !self.left.done() => Glide::going(self.at - top, 0., FOLD_ANIM),
                Some(_) => Glide::going(self.at - top, 0., SLIDE).soft(),
            };
            self.on = Some(on);
        }
        self.at = top + self.off.now();
        if probe().frame_log && !self.off.done() {
            crate::sys::log(format_args!("frame slide y={:.1}", self.at));
        }
        self.at
    }
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub ground: Hsla,
    pub edge: Hsla,
    pub text: Hsla,
    pub dim: Hsla,
    pub pick: Hsla,
    pub pick_text: Hsla,
}

/// The panel's colors in the system's appearance, with the highlight
/// Settings chose (`look::highlight`), and text on it that can be read.
pub fn colors(window: &Window, highlight: &str) -> Colors {
    use tabflip_core::look;
    let dark = probe().appearance.unwrap_or_else(|| matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark));
    let pick = look::highlight(highlight, dark);
    let pick_text = if look::dark_text_on(pick) { rgb(0x1d1d1f).into() } else { gpui::white() };
    if dark {
        Colors { ground: rgba(0x1e1e20f2).into(), edge: rgba(0xffffff1f).into(), text: rgba(0xf5f5f7ff).into(), dim: rgba(0xf5f5f780).into(), pick: rgb(pick).into(), pick_text }
    } else {
        Colors { ground: rgba(0xf6f6f6f5).into(), edge: rgba(0x0000001a).into(), text: rgba(0x1d1d1fff).into(), dim: rgba(0x1d1d1f80).into(), pick: rgb(pick).into(), pick_text }
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        widgets::drawing(window, cx);
        self.scrollers.begin();
        // Put away, or readied for a round and not yet shown: nothing at all, so the window is clear whenever it is on screen without its list.
        if self.put_away() {
            return div().into_any_element();
        }
        let k = self.scale;
        let row_h = ROW_H * k;
        let c = self.controller.read(cx);
        if self.leaving.is_none() {
            if self.went != c.going.serial {
                self.went = c.going.serial;
                self.left = Glide::going(1., 0., FOLD_ANIM);
            }
            let going = (!self.left.done()).then(|| c.going.rows.clone());
            self.seen = Drawn { rows: c.rows.clone(), going, selected: c.selected() };
        }
        let asked = c.asked.clone();
        let colors = colors(window, c.config.highlight());
        let seen = self.seen.clone();
        let lines = seen.lines(row_h, self.left.now());
        let total = lines.last().map_or(0., |l| l.top + l.high);
        let room = self.room as f32 * row_h;

        let chosen = seen.selected.and_then(|s| lines.iter().find(|l| l.ix == Some(s)));
        let plate = chosen.map(|l| {
            if self.on != Some(l.row.is) {
                // Its place once all is still, in sight.
                self.reveal(seen.selected.unwrap_or(0) as f32 * row_h, row_h, room);
            }
            self.plate(l.row.is, l.top)
        });

        // Only the rows in sight are built, with one to spare at either end.
        let from = -f32::from(self.scroll.offset().y);
        let rows: Vec<AnyElement> = lines
            .iter()
            .filter(|l| l.top + l.high > from - row_h && l.top < from + room + row_h)
            .map(|l| {
                // How much of this row the plate covers now: its words take
                // the plate's color exactly as far, and never stand white on
                // the light ground before the plate is under them.
                let covered = plate.map_or(0., |y| ((y + row_h).min(l.top + l.high) - y.max(l.top)).max(0.) / row_h);
                let wanted = asked.contains(&l.row.is);
                let pale = self.motion.amount(&format!("{:?}", l.row.is), wanted, cx);
                let strength = 1. - (1. - ASKED) * pale.unwrap_or(if wanted { 1. } else { 0. });
                let name = mix(if l.row.alone { colors.dim } else { colors.text }, colors.pick_text, covered);
                div()
                    .id(ElementId::Name(format!("{:?}", l.row.is).into()))
                    .absolute()
                    .top(px(l.top))
                    .left_0()
                    .right_0()
                    .h(px(l.high))
                    .overflow_hidden()
                    .opacity(if l.ix.is_some() { strength } else { strength * l.high / row_h })
                    .flex()
                    .items_center()
                    .gap(px(8. * k))
                    .px(px(9. * k))
                    .when_some(l.ix.filter(|_| self.leaving.is_none()), |d, i| {
                        d.on_mouse_move(cx.listener(move |p, e: &MouseMoveEvent, _, cx| {
                            if p.pointer.moved((e.position.x.into(), e.position.y.into())) {
                                p.controller.update(cx, |c, cx| c.hover(i, cx));
                            }
                        }))
                        .on_click(cx.listener(move |p, _, _, cx| p.controller.update(cx, |c, cx| c.click(i, cx))))
                    })
                    .child(match &l.row.icon {
                        Some(icon) => img(icon.clone()).size(px(16. * k)).flex_shrink_0().into_any_element(),
                        None => div().size(px(16. * k)).flex_shrink_0().into_any_element(),
                    })
                    .child(div().flex_shrink_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(13. * k)).text_color(name).child(l.row.label.clone()))
                    .when(!l.row.alone, |d| d.child(div().ml_auto().flex_shrink_0().max_w(px(110. * k)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11. * k)).text_color(mix(colors.dim, colors.pick_text.opacity(0.75), covered)).child(l.row.app.clone())))
                    .when(pale.is_some(), |d| d.child(next_frame()))
                    .into_any_element()
            })
            .collect();
        self.scrollers.name(&self.scroll);
        let plate = plate.map(|y| div().absolute().left_0().right_0().top(px(y)).h(px(row_h)).rounded(px(7. * k)).bg(colors.pick));
        let list = div().relative().size_full().child(
            div().id("rows").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(div().relative().w_full().h(px(total)).children(plate).children(rows)),
        );
        let list = if total > room + 0.5 { list.vertical_scrollbar(&self.scroll).into_any_element() } else { list.into_any_element() };

        // The stack fades in where it is, drifting a few points down into
        // place, and fades out where it is.
        let (there, drift, moving) = match self.leaving {
            Some(at) => {
                let (t, on) = run(at, LEAVE);
                (1. - t, 0., on)
            }
            None => {
                let (t, on) = run(self.shown, ENTER);
                (t, -6. * (1. - t), on)
            }
        };
        let moving = moving || !self.off.done() || !self.left.done();
        let stack = div()
            .w_full()
            .h(px(total.min(room) + 2. * (PAD * k + EDGE)))
            .mt(px(drift))
            .opacity(there)
            .p(px(PAD * k))
            .rounded(px(12. * k))
            .bg(colors.ground)
            .border_1()
            .border_color(colors.edge)
            .shadow_lg()
            .overflow_hidden()
            .child(list);
        div()
            .relative()
            .size_full()
            .p(px(MARGIN))
            .font_family(".SystemUIFont")
            .child(scroll::router(&self.scrollers, cx.entity_id()))
            .child(stack)
            .when(moving, |d| d.child(next_frame()))
            .into_any_element()
    }
}

impl Panel {
    /// Scrolled as little as brings a row's place into the list's room, which is known before anything is laid out.
    fn reveal(&self, top: f32, row_h: f32, room: f32) {
        let from = -f32::from(self.scroll.offset().y);
        let to = if top < from { top } else if top + row_h > from + room { top + row_h - room } else { return };
        self.scroll.set_offset(point(px(0.), px(-to)));
    }
}

/// What a probe asked of the list, read once: the environment is read under a lock, and the list asks at every frame.
struct Probe {
    /// `TABFLIP_APPEARANCE=dark|light`, in place of the system's.
    appearance: Option<bool>,
    /// `TABFLIP_FRAME_LOG`: each frame of the highlight's slide written to the dev log.
    frame_log: bool,
}

fn probe() -> &'static Probe {
    static PROBE: std::sync::OnceLock<Probe> = std::sync::OnceLock::new();
    PROBE.get_or_init(|| Probe {
        appearance: match std::env::var("TABFLIP_APPEARANCE").as_deref() {
            Ok("dark") => Some(true),
            Ok("light") => Some(false),
            _ => None,
        },
        frame_log: std::env::var_os("TABFLIP_FRAME_LOG").is_some(),
    })
}

/// The panel's window, opened once.
pub fn install(cx: &mut App) {
    let controller = controller::get(cx);
    if let Some(handle) = open(controller.clone(), cx) {
        controller.update(cx, |c, _| c.set_panel(handle));
    }
}
