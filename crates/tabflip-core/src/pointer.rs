//! The pointer over the list. The list comes up in the middle of the screen,
//! often under the pointer, and the keys decide until the person really
//! reaches for the mouse: a hand on the desk, or a mouse nudged as the other
//! hand presses the shortcut, chooses nothing.

/// How far the pointer goes, in points, before it counts: more than a nudge,
/// and less than the way to the next row.
pub const REACH: f32 = 8.;

/// Where the pointer was when the keys last had the say, and whether it has
/// been reached for since.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pointer {
    from: Option<(f32, f32)>,
    reached: bool,
}

impl Pointer {
    /// The list came up, or a key moved the choice, with the pointer here.
    pub fn rests(&mut self, at: (f32, f32)) {
        *self = Self { from: Some(at), reached: false };
    }

    /// The pointer is here now: whether it counts. Once reached for, it goes
    /// on counting, however little it moves.
    pub fn moved(&mut self, at: (f32, f32)) -> bool {
        let (x, y) = *self.from.get_or_insert(at);
        self.reached |= (at.0 - x).hypot(at.1 - y) >= REACH;
        self.reached
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nudge_is_not_a_choice() {
        let mut p = Pointer::default();
        p.rests((100., 50.));
        assert!(!p.moved((100., 50.)), "the system says it moved as the list comes up under it");
        assert!(!p.moved((103., 54.)));
        // Back and forth over the same spot goes nowhere.
        assert!(!p.moved((97., 46.)));
        assert!(!p.moved((103., 54.)));
        assert!(p.moved((100., 58.)));
        assert!(p.moved((100., 57.)), "the hand is on it now");
    }

    #[test]
    fn a_key_takes_the_say_back() {
        let mut p = Pointer::default();
        p.rests((0., 0.));
        assert!(p.moved((40., 0.)));
        p.rests((40., 0.));
        assert!(!p.moved((44., 0.)));
        assert!(p.moved((49., 0.)));
    }

    #[test]
    fn from_outside_the_list_the_way_to_it_counts() {
        let mut p = Pointer::default();
        p.rests((-200., 30.));
        assert!(p.moved((1., 30.)));
    }
}
