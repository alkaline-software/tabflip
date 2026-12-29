//! Which row comes first. The window the person is in is first, and after
//! it the others in the order they were last used (`Uses`), so a quick press
//! goes to the one used just before, whatever has been brought up over it
//! since: the Dock brings up every window of an app at a press, and only the
//! one that takes the keyboard was used. Windows on screen that were never
//! used follow, front to back as the system stacks them. Then those put
//! away (minimized, or their app hidden), the latest used first: a quick
//! press opens nothing the person put away while there is a window in sight.
//! The apps with no window to show come last, most recently used first, but
//! for two: one that is in front is where the person is, so it is first, and
//! one whose window is on another desktop (a full screen is one too) stands
//! where that window was used, and picking it goes there.

use std::time::{Duration, Instant};

/// What a row is to the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A window, by the system's number for it where it has one, and its app's process.
    Window { id: Option<u32>, app: i32 },
    /// An app with no window, by its process.
    Alone(i32),
}

/// What the order goes by besides the rows: the window numbers on screen,
/// front to back; the windows and the apps as they were last used; the
/// windows used that are on another desktop; and the app in front.
#[derive(Debug, Clone, Copy)]
pub struct Used<'a> {
    pub stack: &'a [u32],
    pub windows: &'a Uses,
    pub apps: &'a Recent,
    pub elsewhere: &'a [u32],
    pub front: Option<i32>,
}

impl Used<'_> {
    fn on_screen(&self, id: Option<u32>) -> Option<usize> {
        id.and_then(|n| self.stack.iter().position(|s| *s == n))
    }
}

/// The order to show the rows in, as indices into them, and whether the first
/// is where the person is. It is not where the app in front has no row in
/// sight: one left out of the list, or one whose windows are all put away.
/// Rows nothing is known of come last among their kind, in the order given.
pub fn order<T>(rows: &[T], place: impl Fn(&T) -> Place, used: Used) -> (Vec<usize>, bool) {
    let places: Vec<Place> = rows.iter().map(place).collect();
    let here = here(&places, &used);
    let rank = |i: usize| -> (u8, usize) {
        if here == Some(i) {
            return (0, 0);
        }
        match places[i] {
            Place::Window { id, .. } => match (used.on_screen(id), id.and_then(|n| used.windows.position(n))) {
                (Some(_), Some(at)) => (1, at),
                (Some(at), None) => (2, at),
                (None, Some(at)) => (3, at),
                (None, None) => (4, 0),
            },
            Place::Alone(app) => match used.windows.of(app, used.elsewhere) {
                Some(at) => (1, at),
                None => used.apps.position(app as u32).map_or((6, 0), |at| (5, at)),
            },
        }
    };
    let mut ix: Vec<usize> = (0..rows.len()).collect();
    // Stable, so equal ranks keep the order they were listed in; and each
    // ranked once, which looks it up in up to three lists.
    ix.sort_by_cached_key(|&i| rank(i));
    (ix, here.is_some() || used.front.is_none())
}

/// The row where the person is: of the app in front, the window that has the
/// keyboard, or the one on top where that is none of the rows (a dialog's, a
/// palette's) or the app did not say.
fn here(places: &[Place], used: &Used) -> Option<usize> {
    let front = used.front?;
    let mut top = None;
    for (i, place) in places.iter().enumerate() {
        match *place {
            Place::Alone(app) if app == front => return Some(i),
            Place::Window { id, app } if app == front => {
                let Some(at) = used.on_screen(id) else { continue };
                if id == used.windows.latest() {
                    return Some(i);
                }
                if top.is_none_or(|(best, _)| at < best) {
                    top = Some((at, i));
                }
            }
            _ => {}
        }
    }
    top.map(|(_, i)| i)
}

/// The rows of a list looked at again while it is up, as indices into
/// `new`: what was there stays in its place, and what came goes under it. A
/// window minimized from the list, or an app hidden, would by the order
/// above leave for the end from under the person's eyes.
pub fn steady<K: PartialEq>(old: &[K], new: &[K]) -> Vec<usize> {
    let mut ix: Vec<usize> = old.iter().filter_map(|k| new.iter().position(|n| n == k)).collect();
    ix.extend((0..new.len()).filter(|i| !old.contains(&new[*i])));
    ix
}

/// The apps by their processes, most recently used first.
#[derive(Debug, Default, Clone)]
pub struct Recent {
    ids: Vec<u32>,
}

const KEEP: usize = 256;

impl Recent {
    /// `id` was just used.
    pub fn touch(&mut self, id: u32) {
        self.ids.retain(|i| *i != id);
        self.ids.insert(0, id);
        self.ids.truncate(KEEP);
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.ids.iter().position(|i| *i == id)
    }
}

/// How soon a window that gives way to another of its app was only passed: a
/// press on one window of an app brings the app forward with the window it
/// had last, for a moment, before the one pressed.
const PASSING: Duration = Duration::from_millis(400);

/// How long what was picked in the list stands against what an app says: the
/// answer may be from before the pick was carried out.
const SETTLES: Duration = Duration::from_millis(300);

/// The windows by their numbers, each with its app, the latest used first.
#[derive(Debug, Default, Clone)]
pub struct Uses {
    all: Vec<(u32, i32)>,
    /// When the latest one took the keyboard, and where it was in `all`
    /// before, unless it was picked in the list.
    came: Option<(Instant, Option<usize>)>,
    /// The app last picked in the list and when, until it is heard to be in front.
    picked: Option<(i32, Instant)>,
}

impl Uses {
    /// A window of `app` was picked in the list, or `app` itself where it has none.
    pub fn pick(&mut self, id: Option<u32>, app: i32, now: Instant) {
        if let Some(id) = id {
            self.first(id, app);
            self.came = None;
        }
        self.picked = Some((app, now));
    }

    /// The window `id` of `app` has the keyboard.
    pub fn seen(&mut self, id: u32, app: i32, now: Instant) {
        if self.all.first() == Some(&(id, app)) {
            self.picked = self.picked.filter(|(to, _)| *to != app);
            return;
        }
        if self.settling(now).is_some_and(|to| to != app || self.all.first().is_some_and(|w| w.1 == to)) {
            return;
        }
        self.picked = None;
        let passing = self.came.filter(|(at, _)| now.saturating_duration_since(*at) < PASSING);
        if let Some((_, before)) = passing.filter(|_| self.all.first().is_some_and(|w| w.1 == app)) {
            // Back where it was, or gone where it was nowhere.
            let passed = self.all.remove(0);
            if let Some(before) = before {
                self.all.insert(before.min(self.all.len()), passed);
            }
        }
        let before = self.first(id, app);
        self.came = Some((now, before));
    }

    /// The app in front, by what the system says and what was picked a moment ago.
    pub fn front(&self, said: Option<i32>, now: Instant) -> Option<i32> {
        self.settling(now).or(said)
    }

    fn settling(&self, now: Instant) -> Option<i32> {
        self.picked.filter(|(_, at)| now.saturating_duration_since(*at) < SETTLES).map(|(app, _)| app)
    }

    /// Put first, and where it was.
    fn first(&mut self, id: u32, app: i32) -> Option<usize> {
        let before = self.position(id);
        if let Some(before) = before {
            self.all.remove(before);
        }
        self.all.insert(0, (id, app));
        self.all.truncate(KEEP);
        before
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.all.iter().position(|w| w.0 == id)
    }

    pub fn latest(&self) -> Option<u32> {
        self.all.first().map(|w| w.0)
    }

    /// The latest `n` that are not in `stack`: which of them are on another
    /// desktop is asked of the system.
    pub fn out_of_sight(&self, stack: &[u32], n: usize) -> Vec<u32> {
        self.all.iter().map(|w| w.0).filter(|id| !stack.contains(id)).take(n).collect()
    }

    /// Where the latest used of an app's windows among `these` is.
    fn of(&self, app: i32, these: &[u32]) -> Option<usize> {
        self.all.iter().position(|w| w.1 == app && these.contains(&w.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows by number: the tens are the app.
    fn win(id: u32) -> Place {
        Place::Window { id: Some(id), app: (id / 10) as i32 }
    }

    /// The windows used a second apart, the first of them longest ago.
    fn used(ids: &[u32], from: Instant) -> (Uses, Instant) {
        let mut uses = Uses::default();
        let mut now = from;
        for id in ids {
            now += Duration::from_secs(1);
            uses.seen(*id, (id / 10) as i32, now);
        }
        (uses, now + Duration::from_secs(1))
    }

    fn ids(rows: &[Place], used: Used) -> (Vec<u32>, bool) {
        let (ix, here) = order(rows, |r| *r, used);
        let id = |i: usize| match rows[i] {
            Place::Window { id, .. } => id.unwrap_or(0),
            Place::Alone(app) => app as u32,
        };
        (ix.into_iter().map(id).collect(), here)
    }

    #[test]
    fn a_window_used_before_is_second_whatever_was_brought_up_over_it() {
        // In 20, then a press on app 1 in the Dock: 10, 11 and 12 all come up.
        let (uses, _) = used(&[30, 20, 10], Instant::now());
        let rows = [win(10), win(11), win(12), win(20), win(30)];
        let got = ids(&rows, Used { stack: &[10, 11, 12, 20, 30], windows: &uses, apps: &Recent::default(), elsewhere: &[], front: Some(1) });
        assert_eq!(got, (vec![10, 20, 30, 11, 12], true));
    }

    #[test]
    fn never_used_by_the_stack_then_put_away_then_unknown() {
        let (uses, _) = used(&[40, 30, 10], Instant::now());
        // 30 and 40 are put away, 50 is and was never used, one has no number.
        let rows = [win(50), Place::Window { id: None, app: 6 }, win(40), win(30), win(20), win(21), win(10)];
        let got = ids(&rows, Used { stack: &[10, 21, 20], windows: &uses, apps: &Recent::default(), elsewhere: &[], front: Some(1) });
        assert_eq!(got.0, [10, 21, 20, 30, 40, 50, 0]);
    }

    #[test]
    fn at_first_the_stack_is_all_there_is() {
        let got = ids(&[win(10), win(20), win(30)], Used { stack: &[20, 30, 10], windows: &Uses::default(), apps: &Recent::default(), elsewhere: &[], front: Some(2) });
        assert_eq!(got, (vec![20, 30, 10], true));
    }

    /// The window in front is where the person is, though it said nothing of having the keyboard, or a dialog of its app has it.
    #[test]
    fn the_app_in_front_has_the_first_row() {
        let (mut uses, now) = used(&[11, 10, 20], Instant::now());
        let rows = [win(10), win(11), win(20)];
        let stack = [11, 10, 20];
        let apps = Recent::default();
        assert_eq!(ids(&rows, Used { stack: &stack, windows: &uses, apps: &apps, elsewhere: &[], front: Some(1) }), (vec![11, 20, 10], true));
        uses.seen(19, 1, now);
        assert_eq!(ids(&rows, Used { stack: &stack, windows: &uses, apps: &apps, elsewhere: &[], front: Some(1) }), (vec![11, 20, 10], true));
    }

    /// Its one window minimized, the app is still in front, with nothing in sight: the first row is somewhere else, and a press goes there.
    #[test]
    fn with_its_windows_put_away_the_app_in_front_is_nowhere() {
        let (uses, _) = used(&[30, 20, 10], Instant::now());
        let rows = [win(10), win(20), win(30)];
        let got = ids(&rows, Used { stack: &[20, 30], windows: &uses, apps: &Recent::default(), elsewhere: &[], front: Some(1) });
        assert_eq!(got, (vec![20, 30, 10], false));
    }

    #[test]
    fn apps_with_no_window_come_last_but_for_the_one_in_front() {
        let rows = [Place::Alone(1), Place::Alone(2), win(100), Place::Alone(3), Place::Window { id: None, app: 4 }];
        let mut apps = Recent::default();
        apps.touch(3);
        let windows = Uses::default();
        let got = |front| ids(&rows, Used { stack: &[100], windows: &windows, apps: &apps, elsewhere: &[], front }).0;
        assert_eq!(got(None), [100, 0, 3, 1, 2]);
        assert_eq!(got(Some(2)), [2, 100, 0, 3, 1]);
    }

    /// In app 1's full screen, from app 2 on the desktop: app 2 has no window here, and is what was used before. App 3's was closed.
    #[test]
    fn a_window_on_another_desktop_keeps_its_place_by_its_app() {
        let (uses, _) = used(&[40, 20, 30, 10], Instant::now());
        let rows = [win(10), win(40), Place::Alone(2), Place::Alone(3)];
        let mut apps = Recent::default();
        for app in [4, 2, 3, 1] {
            apps.touch(app);
        }
        let got = ids(&rows, Used { stack: &[10], windows: &uses, apps: &apps, elsewhere: &[20], front: Some(1) });
        assert_eq!(got, (vec![10, 2, 40, 3], true));
    }

    /// A press on 11 brings app 1 forward with 10, which it had last, for a moment.
    #[test]
    fn a_window_passed_on_the_way_was_not_used() {
        let (mut uses, now) = used(&[10, 11, 30, 20], Instant::now());
        uses.seen(11, 1, now);
        uses.seen(10, 1, now + Duration::from_millis(40));
        assert_eq!(uses.all.iter().map(|w| w.0).collect::<Vec<_>>(), [10, 20, 30, 11]);
        // One never used before is as if it never was.
        let (mut uses, now) = used(&[20], Instant::now());
        uses.seen(11, 1, now);
        uses.seen(10, 1, now + Duration::from_millis(40));
        assert_eq!(uses.all, [(10, 1), (20, 2)]);
        // Stayed in, it was used.
        uses.seen(12, 1, now + Duration::from_secs(3));
        assert_eq!(uses.all, [(12, 1), (10, 1), (20, 2)]);
        // Another app's is a choice, however short.
        uses.seen(30, 3, now + Duration::from_millis(3100));
        uses.seen(20, 2, now + Duration::from_millis(3200));
        assert_eq!(uses.all, [(20, 2), (30, 3), (12, 1), (10, 1)]);
    }

    /// Two quick presses, one after the other, go there and back.
    #[test]
    fn a_pick_stands_until_it_is_carried_out() {
        let (mut uses, now) = used(&[30, 20, 10], Instant::now());
        uses.pick(Some(20), 2, now);
        let soon = now + Duration::from_millis(80);
        // The system still says app 1, and so does the look.
        assert_eq!(uses.front(Some(1), soon), Some(2));
        uses.seen(10, 1, soon);
        assert_eq!(uses.all, [(20, 2), (10, 1), (30, 3)]);
        // App 2 comes forward with its other window first.
        uses.seen(21, 2, soon);
        assert_eq!(uses.latest(), Some(20));
        // Heard to be there, it is over: what comes after is the person's.
        uses.seen(20, 2, soon);
        assert_eq!(uses.front(Some(1), soon), Some(1));
        uses.seen(10, 1, soon);
        assert_eq!(uses.latest(), Some(10));
        // One that never came forward is let go of.
        uses.pick(Some(30), 3, now);
        let later = now + Duration::from_secs(1);
        assert_eq!(uses.front(Some(1), later), Some(1));
        uses.seen(10, 1, later);
        assert_eq!(uses.latest(), Some(10));
    }

    /// An app picked with no window here comes forward with one of its own.
    #[test]
    fn an_app_picked_by_itself_says_which_window() {
        let (mut uses, now) = used(&[20, 10], Instant::now());
        uses.pick(None, 2, now);
        assert_eq!(uses.latest(), Some(10));
        uses.seen(10, 1, now);
        uses.seen(20, 2, now + Duration::from_millis(100));
        assert_eq!(uses.latest(), Some(20));
    }

    #[test]
    fn what_is_asked_of_the_other_desktops() {
        let (uses, _) = used(&[40, 30, 20, 10], Instant::now());
        assert_eq!(uses.out_of_sight(&[10, 30], 8), [20, 40]);
        assert_eq!(uses.out_of_sight(&[], 2), [10, 20]);
    }

    #[test]
    fn a_list_looked_at_again_keeps_its_places() {
        assert_eq!(steady(&["a", "b", "c"], &["c", "d", "a"]), [2, 0, 1]);
        assert_eq!(steady(&[], &["a", "b"]), [0, 1]);
    }

    #[test]
    fn touch_moves_to_front_once() {
        let mut r = Recent::default();
        r.touch(1);
        r.touch(2);
        r.touch(1);
        assert_eq!(r.position(1), Some(0));
        assert_eq!(r.position(2), Some(1));
        assert_eq!(r.ids.len(), 2);
    }
}
