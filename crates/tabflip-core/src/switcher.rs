//! What the switcher does with each key, as states and the effects the
//! app carries out. No clock and no OS here: the app says when the delay
//! has passed and when the list is ready.
//!
//! A press of the shortcut starts a round. The windows are listed while
//! the shortcut is held, and the list shows once the appear delay has
//! passed and the windows are in. Letting go of the held modifiers picks
//! the selected window, at any point: a quick press and release picks the
//! window used before this one without the list ever showing.
//!
//! The selection is kept as a step count from the first window until the
//! list's length is known, so keys pressed before the windows are in
//! still count.
//!
//! A press past an end goes round to the other. A key held down repeats, and
//! stops at the end it comes to: nobody can let go on a row of a list that
//! goes round and round.
//!
//! A letter does something to the window chosen and leaves the list up
//! (`act`). Letting go after it brings nothing forward until the choice has
//! moved again: a window just minimized would come straight back, and one
//! closed would send the person to the window that took its row.

use crate::keys::Act;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// A round began: list the windows and start the delay, both tagged
    /// with this round's number.
    Begin(u64),
    /// Show the list.
    Show,
    /// The selection moved while the list shows.
    Redraw,
    /// Bring this window (an index into the list) to the front, and close.
    Focus(usize),
    /// Do this to a row, the list staying up.
    Act(Act, usize),
    /// Close without changing anything.
    Close,
}

#[derive(Debug, Default)]
pub struct Switcher {
    round: u64,
    active: bool,
    steps: i64,
    len: Option<usize>,
    delay_done: bool,
    shown: bool,
    released: bool,
    /// The windows in are this round's own look, not the ones remembered from the last.
    fresh: bool,
    /// Something was done to the row chosen, and the choice has not moved since.
    acted: bool,
    /// Where the person is has no row, and the steps are counted from before the first (`enter`).
    outside: bool,
}

impl Switcher {
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// The round's own look is in: one that comes now was taken again while the list is up.
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }

    pub fn round(&self) -> u64 {
        self.round
    }

    /// The selected window, once the list is in.
    pub fn selected(&self) -> Option<usize> {
        match self.len {
            Some(0) | None => None,
            Some(n) => Some(self.steps.rem_euclid(n as i64) as usize),
        }
    }

    /// The shortcut was pressed, with ⇧ when `back`, or its key is `held`.
    pub fn trigger(&mut self, back: bool, held: bool) -> Option<Effect> {
        if !self.active {
            self.round += 1;
            *self = Switcher { round: self.round, active: true, steps: if back { -1 } else { 1 }, ..Default::default() };
            return Some(Effect::Begin(self.round));
        }
        self.step(if back { -1 } else { 1 }, held)
    }

    /// Up or down a row: by a press, round from an end to the other, and by a key `held` down, no farther than the end. Before the rows are in, a held key counts for nothing: where the end is is not known.
    pub fn step(&mut self, by: i64, held: bool) -> Option<Effect> {
        if !self.active {
            return None;
        }
        if held {
            let to = self.selected()? as i64 + by;
            if to < 0 || self.len.is_none_or(|n| to >= n as i64) {
                return None;
            }
        }
        self.steps += by;
        self.acted = false;
        self.shown.then_some(Effect::Redraw)
    }

    /// The pointer is over row `i`.
    pub fn hover(&mut self, i: usize) -> Option<Effect> {
        if !self.shown || self.selected() == Some(i) {
            return None;
        }
        self.steps = i as i64;
        self.acted = false;
        Some(Effect::Redraw)
    }

    /// Row `i` was clicked.
    pub fn click(&mut self, i: usize) -> Option<Effect> {
        if !self.shown || self.len.is_none_or(|n| i >= n) {
            return None;
        }
        self.steps = i as i64;
        self.acted = false;
        self.finish()
    }

    /// A letter was pressed: `what` done to the row chosen, once the list is up and there is one to see it done to.
    pub fn act(&mut self, what: Act) -> Option<Effect> {
        let row = self.selected().filter(|_| self.active && self.shown)?;
        self.acted = true;
        Some(Effect::Act(what, row))
    }

    /// The round's own look at the windows is in, replacing any remembered ones; `inside` is whether where the person is has a row in it (`enter`).
    pub fn listed(&mut self, round: u64, len: usize, inside: bool) -> Option<Effect> {
        if !self.active || round != self.round {
            return None;
        }
        self.enter(len, inside);
        self.fresh = true;
        if self.released {
            return self.finish();
        }
        if self.shown {
            // The last row is gone: there is nothing to choose from.
            return if len == 0 { self.cancel() } else { Some(Effect::Redraw) };
        }
        self.show_if_ready()
    }

    /// The rows are known. The first is where the person is, and a press goes to the one after it. Where that has no row (an app left out of the list is in front, or one whose windows are all put away), the first is already somewhere else, and the first press down goes to it. The round's own look may say otherwise than the remembered windows did, and counts until the list has shown.
    fn enter(&mut self, len: usize, inside: bool) {
        self.len = Some(len);
        if self.shown || self.outside != inside {
            return;
        }
        if inside {
            self.steps += 1;
        } else if self.steps > 0 {
            self.steps -= 1;
        } else {
            return;
        }
        self.outside = !inside;
    }

    /// The windows remembered from the last look, in at once while the round's own look is out. They may be shown and moved through, but a pick waits for the fresh look: a window opened since the last look is missing from them, and a quick press would go to the wrong one.
    pub fn remembered(&mut self, round: u64, len: usize, inside: bool) -> Option<Effect> {
        if !self.active || round != self.round || self.fresh {
            return None;
        }
        self.enter(len, inside);
        if self.shown {
            return Some(Effect::Redraw);
        }
        self.show_if_ready()
    }

    /// Select row `i` with no effect of its own: the same window, where a
    /// fresh list put it. Before the list has shown nobody has chosen a
    /// window yet, only how many down to go: with a window opened since the
    /// last look now in front, the one that was second is third, and a quick
    /// press goes to the one before the new one.
    pub fn keep(&mut self, i: usize) {
        if self.active && self.shown {
            self.steps = i as i64;
        }
    }

    /// The round's appear delay has passed.
    pub fn delay_passed(&mut self, round: u64) -> Option<Effect> {
        if !self.active || round != self.round {
            return None;
        }
        self.delay_done = true;
        self.show_if_ready()
    }

    /// The held modifiers were let go, or Return was pressed.
    pub fn release(&mut self) -> Option<Effect> {
        if !self.active {
            return None;
        }
        if !self.fresh {
            // Picked as soon as the round's own look is in.
            self.released = true;
            return None;
        }
        self.finish()
    }

    pub fn cancel(&mut self) -> Option<Effect> {
        if !self.active {
            return None;
        }
        self.end();
        Some(Effect::Close)
    }

    fn show_if_ready(&mut self) -> Option<Effect> {
        if self.delay_done && self.len.is_some_and(|n| n > 0) && !self.shown {
            self.shown = true;
            return Some(Effect::Show);
        }
        None
    }

    fn finish(&mut self) -> Option<Effect> {
        let picked = self.selected().filter(|_| !self.acted);
        self.end();
        Some(picked.map_or(Effect::Close, Effect::Focus))
    }

    fn end(&mut self) {
        let round = self.round;
        *self = Switcher { round, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Effect::{Begin, Close, Focus, Redraw, Show};

    #[test]
    fn quick_press_picks_the_previous_window_unseen() {
        let mut s = Switcher::default();
        assert_eq!(s.trigger(false, false), Some(Begin(1)));
        assert_eq!(s.listed(1, 4, true), None);
        assert_eq!(s.release(), Some(Focus(1)));
        assert!(!s.is_active());
    }

    #[test]
    fn a_pick_on_the_remembered_windows_waits_for_the_fresh_look() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.remembered(1, 3, true), None);
        assert_eq!(s.release(), None);
        assert_eq!(s.listed(1, 4, true), Some(Focus(1)));
    }

    #[test]
    fn the_remembered_windows_show_while_the_fresh_look_is_out() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.delay_passed(1), None);
        assert_eq!(s.remembered(1, 3, true), Some(Show));
        assert_eq!(s.step(1, false), Some(Redraw));
        assert_eq!(s.listed(1, 3, true), Some(Redraw));
        assert_eq!(s.release(), Some(Focus(2)));
    }

    #[test]
    fn release_before_the_list_is_in_waits_for_it() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.release(), None);
        assert_eq!(s.listed(1, 3, true), Some(Focus(1)));
    }

    #[test]
    fn shows_after_delay_and_list_in_either_order() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.delay_passed(1), None);
        assert_eq!(s.listed(1, 3, true), Some(Show));

        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.listed(1, 3, true), None);
        assert_eq!(s.delay_passed(1), Some(Show));
        assert_eq!(s.delay_passed(1), None);
    }

    #[test]
    fn tab_cycles_and_wraps_shift_goes_back() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.listed(1, 3, true);
        s.delay_passed(1);
        assert_eq!(s.selected(), Some(1));
        assert_eq!(s.trigger(false, false), Some(Redraw));
        assert_eq!(s.selected(), Some(2));
        s.trigger(false, false);
        assert_eq!(s.selected(), Some(0));
        s.trigger(true, false);
        assert_eq!(s.selected(), Some(2));
        assert_eq!(s.release(), Some(Focus(2)));
    }

    #[test]
    fn held_it_stops_at_the_end_and_a_press_goes_round() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.trigger(false, true), None, "nothing to stop at yet");
        s.listed(1, 3, true);
        s.delay_passed(1);
        assert_eq!(s.trigger(false, true), Some(Redraw));
        assert_eq!(s.trigger(false, true), None);
        assert_eq!(s.step(1, true), None);
        assert_eq!(s.selected(), Some(2));
        assert_eq!(s.trigger(false, false), Some(Redraw));
        assert_eq!(s.selected(), Some(0));
        // Back the same way, by ⇧ and by the arrow.
        assert_eq!(s.trigger(true, true), None);
        assert_eq!(s.step(-1, true), None);
        assert_eq!(s.selected(), Some(0));
        s.step(-1, false);
        assert_eq!(s.selected(), Some(2));
        s.step(-1, true);
        s.step(-1, true);
        s.step(-1, true);
        assert_eq!(s.selected(), Some(0));
        assert_eq!(s.release(), Some(Focus(0)));
    }

    /// ⇧ with the shortcut starts at the last row, and held goes up from it.
    #[test]
    fn held_back_from_the_last_it_goes_to_the_first() {
        let mut s = Switcher::default();
        s.trigger(true, false);
        s.listed(1, 4, true);
        s.delay_passed(1);
        for _ in 0..9 {
            s.trigger(true, true);
        }
        assert_eq!(s.selected(), Some(0));
    }

    #[test]
    fn shift_first_starts_at_the_last() {
        let mut s = Switcher::default();
        s.trigger(true, false);
        s.listed(1, 5, true);
        assert_eq!(s.selected(), Some(4));
    }

    #[test]
    fn keys_before_the_list_still_count() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.trigger(false, false);
        s.trigger(false, false);
        s.listed(1, 2, true);
        assert_eq!(s.selected(), Some(1));
    }

    #[test]
    fn escape_cancels_and_stale_rounds_are_ignored() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.cancel(), Some(Close));
        assert_eq!(s.listed(1, 3, true), None);
        assert_eq!(s.trigger(false, false), Some(Begin(2)));
        assert_eq!(s.delay_passed(1), None);
        assert_eq!(s.listed(1, 3, true), None);
        assert_eq!(s.listed(2, 3, true), None);
        assert_eq!(s.delay_passed(2), Some(Show));
    }

    #[test]
    fn a_fresh_list_replaces_the_remembered_one() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.listed(1, 3, true), None);
        assert_eq!(s.delay_passed(1), Some(Show));
        s.trigger(false, false);
        assert_eq!(s.listed(1, 4, true), Some(Redraw));
        s.keep(3);
        assert_eq!(s.selected(), Some(3));
        assert_eq!(s.release(), Some(Focus(3)));
        assert_eq!(s.listed(1, 5, true), None);
    }

    #[test]
    fn one_window_or_none() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.listed(1, 1, true);
        assert_eq!(s.release(), Some(Focus(0)));

        s.trigger(false, false);
        s.listed(2, 0, true);
        assert_eq!(s.release(), Some(Close));
    }

    #[test]
    fn pointer_selects_and_clicks() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.hover(2), None); // not shown yet
        s.listed(1, 4, true);
        s.delay_passed(1);
        assert_eq!(s.hover(3), Some(Redraw));
        assert_eq!(s.hover(3), None);
        assert_eq!(s.click(9), None);
        assert_eq!(s.click(2), Some(Focus(2)));
    }

    /// The list shows what was there at the last look, [A, B], with a window
    /// opened since in front: [C, A, B]. A quick press goes to A.
    #[test]
    fn a_quick_press_counts_from_the_window_in_front_now() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.remembered(1, 2, true);
        s.release();
        s.keep(2);
        assert_eq!(s.listed(1, 3, true), Some(Focus(1)));
    }

    #[test]
    fn with_the_app_in_front_left_out_a_press_goes_to_the_first() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.remembered(1, 3, false);
        assert_eq!(s.listed(1, 3, false), None);
        assert_eq!(s.selected(), Some(0));
        s.trigger(false, false);
        assert_eq!(s.selected(), Some(1));
        // The look says there is a row for it after all: a window opened since.
        s.cancel();
        s.trigger(false, false);
        s.remembered(2, 3, false);
        assert_eq!(s.selected(), Some(0));
        s.listed(2, 4, true);
        assert_eq!(s.selected(), Some(1));
        // Back still starts from the last.
        s.cancel();
        s.trigger(true, false);
        s.listed(3, 3, false);
        assert_eq!(s.selected(), Some(2));
    }

    #[test]
    fn a_letter_acts_on_the_row_and_letting_go_undoes_nothing() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        assert_eq!(s.act(Act::Quit), None);
        s.listed(1, 4, true);
        assert_eq!(s.act(Act::Quit), None, "nobody has seen the list");
        s.delay_passed(1);
        assert_eq!(s.act(Act::Close), Some(Effect::Act(Act::Close, 1)));
        assert_eq!(s.listed(1, 3, true), Some(Redraw));
        assert_eq!(s.release(), Some(Close));
        // Moved on, it picks again.
        s.trigger(false, false);
        s.listed(2, 4, true);
        s.delay_passed(2);
        s.act(Act::Minimize);
        s.step(1, false);
        assert_eq!(s.release(), Some(Focus(2)));
    }

    #[test]
    fn a_list_with_nothing_left_closes() {
        let mut s = Switcher::default();
        s.trigger(false, false);
        s.listed(1, 1, true);
        s.delay_passed(1);
        s.act(Act::Quit);
        assert_eq!(s.listed(1, 0, true), Some(Close));
        assert!(!s.is_active());
        // And one with nothing in it never shows.
        s.trigger(false, false);
        s.listed(2, 0, true);
        assert_eq!(s.delay_passed(2), None);
    }
}
