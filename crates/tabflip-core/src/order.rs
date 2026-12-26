//! Which row comes first. The windows on screen are in the order the
//! system stacks them, front to back, so the one in front is first and
//! the one used before it second. Windows that are not on screen
//! (minimized, or their app hidden) follow, most recently used first, as
//! the app has seen them used (`Recent`). The apps with no window to show
//! come last, most recently used first, but for one that is in front: it
//! is where the person is, so it is first, and a quick press goes to the
//! window under it.

/// What a row is to the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A window, by the system's number for it where it has one.
    Window(Option<u32>),
    /// An app with no window, by its process.
    Alone(i32),
}

/// What the order goes by besides the rows: the window numbers on screen,
/// front to back; the windows and the apps as they were last used; and the
/// app in front.
#[derive(Debug, Clone, Copy)]
pub struct Used<'a> {
    pub stack: &'a [u32],
    pub windows: &'a Recent,
    pub apps: &'a Recent,
    pub front: Option<i32>,
}

/// The order to show `rows` in, as indices into it. Rows nothing is known
/// of come last among their kind, in the order given.
pub fn order<T>(rows: &[T], place: impl Fn(&T) -> Place, used: Used) -> Vec<usize> {
    let rank = |row: &T| -> (u8, usize) {
        match place(row) {
            Place::Alone(pid) if used.front == Some(pid) => (0, 0),
            Place::Window(Some(n)) => match used.stack.iter().position(|s| *s == n) {
                Some(at) => (1, at),
                None => used.windows.position(n).map_or((3, 0), |at| (2, at)),
            },
            Place::Window(None) => (3, 0),
            Place::Alone(pid) => used.apps.position(pid as u32).map_or((5, 0), |at| (4, at)),
        }
    };
    let mut ix: Vec<usize> = (0..rows.len()).collect();
    // Stable, so equal ranks keep the order they were listed in.
    ix.sort_by_key(|&i| rank(&rows[i]));
    ix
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

/// Window numbers, or processes, most recently used first.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_screen_by_stack_then_recent_then_rest() {
        // (id) for each window, as the apps listed them.
        let windows = [Some(10), Some(20), Some(30), None, Some(40), Some(50)];
        let stack = [20, 10];
        let mut recent = Recent::default();
        recent.touch(40);
        recent.touch(30); // 30 used after 40
        let got = order(&windows, |w| Place::Window(*w), Used { stack: &stack, windows: &recent, apps: &Recent::default(), front: None });
        assert_eq!(got, [1, 0, 2, 4, 3, 5]);
    }

    #[test]
    fn apps_with_no_window_come_last_but_for_the_one_in_front() {
        let rows = [Place::Alone(1), Place::Alone(2), Place::Window(Some(10)), Place::Alone(3), Place::Window(None)];
        let mut apps = Recent::default();
        apps.touch(3);
        let windows = Recent::default();
        let got = |front| order(&rows, |r| *r, Used { stack: &[10], windows: &windows, apps: &apps, front });
        assert_eq!(got(None), [2, 4, 3, 0, 1]);
        assert_eq!(got(Some(2)), [1, 2, 4, 3, 0]);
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
