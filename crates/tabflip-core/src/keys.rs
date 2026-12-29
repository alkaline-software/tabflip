//! What a key does, seen before any app has it: whether it is kept from the
//! app in front, and what the switcher is told of it.
//!
//! The tap asks this of every key pressed on the Mac (`tap.rs`), so it is a
//! few comparisons and nothing else. Closed, the switcher takes its shortcut
//! alone; open, every key; and while Settings wait for a shortcut, every
//! press, to say what it was.

use crate::shortcut::{self, Shortcut};

/// What the switcher is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The shortcut, with ⇧ when `back`; `held` when its key was not let go
    /// since the last one and repeats.
    Trigger { back: bool, held: bool },
    /// Up or down the list.
    Step { by: i64, held: bool },
    /// The held modifiers were let go, or Return pressed: pick.
    Release,
    Escape,
    /// Something done to the chosen row, the list staying up.
    Act(Act),
    /// What was pressed while Settings record a shortcut.
    Recorded { flags: u64, key: u16 },
}

/// What a letter does to the row chosen while the list is up, as the same
/// letter with ⌘ does in the app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Q: the app is asked to quit, and asks what it always asks.
    Quit,
    /// H: the app is hidden; hidden already, shown again.
    Hide,
    /// W: the window is closed, by its own close button.
    Close,
    /// M: the window is minimized; minimized already, brought back.
    Minimize,
}

impl Act {
    pub const ALL: [Act; 4] = [Act::Quit, Act::Hide, Act::Close, Act::Minimize];

    /// Whether it can be done to a row: an app with no window has none to
    /// close, and the Finder, the desktop's own app, is not quit, as the
    /// system's ⌘Tab does not quit it.
    pub fn fits(self, bundle_id: &str, alone: bool) -> bool {
        match self {
            Act::Quit => bundle_id != "com.apple.finder",
            Act::Hide => true,
            Act::Close | Act::Minimize => !alone,
        }
    }
}

/// The key each letter is on, in the order of `Act::ALL`: q, h, w, m. A key
/// code is a place on the keyboard, and Q is not in one place on all of
/// them: on a French one the key at the US Q is A.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letters(pub [u16; 4]);

impl Letters {
    pub const CHARS: [char; 4] = ['q', 'h', 'w', 'm'];

    /// A key code no key has.
    pub const NOWHERE: u16 = 0xFFFF;

    /// The letters by what each key types with ⌘ held.
    pub fn found(typed: impl Fn(u16) -> Option<char>) -> Self {
        let mut at = [Self::NOWHERE; 4];
        for code in 0..128 {
            let Some(c) = typed(code) else { continue };
            if let Some(i) = Self::CHARS.iter().position(|l| *l == c.to_ascii_lowercase()) {
                if at[i] == Self::NOWHERE {
                    at[i] = code;
                }
            }
        }
        Self(at)
    }

    fn act(&self, code: u16) -> Option<Act> {
        self.0.iter().position(|c| *c == code).map(|i| Act::ALL[i])
    }
}

impl Default for Letters {
    /// Where a US keyboard has them.
    fn default() -> Self {
        Self([12, 4, 13, 46])
    }
}

/// A key as the system tells of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Pressed, or held down and repeating.
    Down { code: u16, flags: u64, repeat: bool },
    Up { code: u16 },
    /// The modifiers held changed.
    Flags(u64),
}

/// What the tap goes by.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keys {
    pub shortcut: Shortcut,
    pub letters: Letters,
    /// The switcher is open: from the shortcut's press to its pick.
    pub open: bool,
    /// Settings wait for a shortcut.
    pub recording: bool,
    /// The key still down whose press was kept from the app in front.
    pub kept: Option<u16>,
}

/// What becomes of a key: kept from the app in front or not, what the
/// switcher is told, and whether it is open after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub keep: bool,
    pub said: Option<Key>,
    pub open: bool,
}

impl Keys {
    pub fn answer(&self, seen: Seen) -> Answer {
        let Shortcut { hold, key } = self.shortcut;
        let open = self.open;
        let pass = Answer { keep: false, said: None, open };
        match seen {
            // Modifiers always pass, so every app agrees on what is held.
            Seen::Flags(flags) if open && flags & hold != hold => Answer { said: Some(Key::Release), open: false, ..pass },
            Seen::Flags(_) => pass,
            // A key let go while open is the switcher's too, or the app in
            // front would see a release with no press; and so is one whose
            // press was, let go after the list has closed.
            Seen::Up { code } => Answer { keep: open || self.recording || self.kept == Some(code), ..pass },
            // Tab still down as ⌘ is let go goes on repeating, and would be
            // typed into the window just picked.
            Seen::Down { code, repeat: true, .. } if !open && !self.recording && self.kept == Some(code) => Answer { keep: true, ..pass },
            Seen::Down { code, flags, repeat } => {
                let mods = flags & shortcut::MODS;
                if self.recording {
                    return Answer { keep: true, said: (!repeat).then_some(Key::Recorded { flags: mods, key: code }), open };
                }
                // Open with the modifiers no longer held: their release was
                // missed (the tap was off for a moment). Pick, and let the
                // key through, rather than keep every key from every app.
                if open && flags & hold != hold {
                    return Answer { said: Some(Key::Release), open: false, ..pass };
                }
                // ` with the held modifiers is the shortcut backwards,
                // unless the shortcut's own key is `.
                let grave = code == shortcut::GRAVE && key != shortcut::GRAVE;
                let back = mods & shortcut::SHIFT != 0 || grave;
                if !open {
                    if !(code == key || grave) || hold == 0 || mods & !shortcut::SHIFT != hold {
                        return pass;
                    }
                    // Only a press opens it: a key held down since before
                    // the modifiers were is not one.
                    if repeat {
                        return Answer { keep: true, ..pass };
                    }
                    return Answer { keep: true, said: Some(Key::Trigger { back, held: false }), open: true };
                }
                let said = match code {
                    _ if code == key || grave => Some(Key::Trigger { back, held: repeat }),
                    shortcut::ESCAPE => Some(Key::Escape),
                    shortcut::RETURN | shortcut::KEYPAD_ENTER => Some(Key::Release),
                    shortcut::UP | shortcut::LEFT => Some(Key::Step { by: -1, held: repeat }),
                    shortcut::DOWN | shortcut::RIGHT => Some(Key::Step { by: 1, held: repeat }),
                    // Once a press: a key held down repeats, and Q held
                    // would quit one app after another. With the modifiers
                    // that hold the list, or ⌘ beside them where they are
                    // others, and nothing more.
                    _ if !repeat && mods & !shortcut::CMD == hold & !shortcut::CMD => self.letters.act(code).map(Key::Act),
                    _ => None,
                };
                Answer { keep: true, said, open: !matches!(said, Some(Key::Escape | Key::Release)) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shortcut::{ALT, CMD, DOWN, ESCAPE, GRAVE, RETURN, SHIFT, TAB};

    const Q: u16 = 12;
    const A: u16 = 0;

    fn down(code: u16, flags: u64) -> Seen {
        Seen::Down { code, flags, repeat: false }
    }

    fn open() -> Keys {
        Keys { open: true, ..Keys::default() }
    }

    #[test]
    fn closed_it_takes_the_shortcut_alone() {
        let k = Keys::default();
        assert_eq!(k.answer(down(TAB, CMD)), Answer { keep: true, said: Some(Key::Trigger { back: false, held: false }), open: true });
        assert_eq!(k.answer(down(TAB, CMD | SHIFT)).said, Some(Key::Trigger { back: true, held: false }));
        assert_eq!(k.answer(down(GRAVE, CMD)).said, Some(Key::Trigger { back: true, held: false }));
        for other in [down(TAB, 0), down(TAB, CMD | ALT), down(Q, CMD), down(ESCAPE, 0), Seen::Up { code: TAB }, Seen::Flags(0), Seen::Flags(CMD)] {
            assert_eq!(k.answer(other), Answer { keep: false, said: None, open: false }, "{other:?}");
        }
    }

    #[test]
    fn open_it_keeps_every_key_and_lets_modifiers_pass() {
        let k = open();
        assert_eq!(k.answer(down(DOWN, CMD)), Answer { keep: true, said: Some(Key::Step { by: 1, held: false }), open: true });
        assert_eq!(k.answer(down(A, CMD)), Answer { keep: true, said: None, open: true });
        assert_eq!(k.answer(Seen::Up { code: TAB }), Answer { keep: true, said: None, open: true });
        assert_eq!(k.answer(down(ESCAPE, CMD)), Answer { keep: true, said: Some(Key::Escape), open: false });
        assert_eq!(k.answer(down(RETURN, CMD)).said, Some(Key::Release));
        assert_eq!(k.answer(Seen::Flags(CMD | SHIFT)), Answer { keep: false, said: None, open: true });
        assert_eq!(k.answer(Seen::Flags(SHIFT)), Answer { keep: false, said: Some(Key::Release), open: false });
        // Their release missed, the next key is let through.
        assert_eq!(k.answer(down(A, 0)), Answer { keep: false, said: Some(Key::Release), open: false });
    }

    #[test]
    fn a_key_held_says_so_and_opens_nothing() {
        let held = |code, flags| Seen::Down { code, flags, repeat: true };
        assert_eq!(open().answer(held(TAB, CMD)).said, Some(Key::Trigger { back: false, held: true }));
        assert_eq!(open().answer(held(TAB, CMD | SHIFT)).said, Some(Key::Trigger { back: true, held: true }));
        assert_eq!(open().answer(held(DOWN, CMD)).said, Some(Key::Step { by: 1, held: true }));
        assert_eq!(Keys::default().answer(held(TAB, CMD)), Answer { keep: true, said: None, open: false });
    }

    /// ⌘ let go with Tab still down, or a row clicked: neither the repeats nor the release is the app's, and the next press is a new one.
    #[test]
    fn a_key_still_down_as_the_list_closes_is_not_typed() {
        let k = Keys { kept: Some(TAB), ..Keys::default() };
        for flags in [0, CMD] {
            assert_eq!(k.answer(Seen::Down { code: TAB, flags, repeat: true }), Answer { keep: true, said: None, open: false });
        }
        assert!(k.answer(Seen::Up { code: TAB }).keep);
        assert!(!k.answer(Seen::Up { code: A }).keep);
        assert!(!k.answer(Seen::Down { code: A, flags: 0, repeat: true }).keep);
        assert!(!k.answer(down(TAB, 0)).keep);
        assert_eq!(k.answer(down(TAB, CMD)).said, Some(Key::Trigger { back: false, held: false }));
    }

    #[test]
    fn a_letter_acts_once_a_press() {
        let k = open();
        assert_eq!(k.answer(down(Q, CMD)), Answer { keep: true, said: Some(Key::Act(Act::Quit)), open: true });
        assert_eq!(k.answer(Seen::Down { code: Q, flags: CMD, repeat: true }), Answer { keep: true, said: None, open: true });
        // ⇧⌘Q logs a person out, and ⌥⌘Q is an app's own: neither is Q.
        assert_eq!(k.answer(down(Q, CMD | SHIFT)).said, None);
        assert_eq!(k.answer(down(Q, CMD | ALT)).said, None);
        // Held by ⌥, the letter alone, or with the ⌘ the hand is used to.
        let alt = Keys { shortcut: Shortcut { hold: ALT, key: TAB }, ..open() };
        assert_eq!(alt.answer(down(Q, ALT)).said, Some(Key::Act(Act::Quit)));
        assert_eq!(alt.answer(down(Q, ALT | CMD)).said, Some(Key::Act(Act::Quit)));
        // The shortcut's own key is the shortcut's first.
        let w = Keys { shortcut: Shortcut { hold: ALT, key: 13 }, ..open() };
        assert_eq!(w.answer(down(13, ALT)).said, Some(Key::Trigger { back: false, held: false }));
    }

    /// On a French keyboard Q is where the US A is, and M beside L.
    #[test]
    fn letters_are_found_by_what_they_type() {
        let french = Letters::found(|code| match code {
            0 => Some('q'),
            4 => Some('h'),
            6 => Some('W'),
            41 => Some('m'),
            12 => Some('a'),
            _ => None,
        });
        assert_eq!(french, Letters([0, 4, 6, 41]));
        let k = Keys { letters: french, ..open() };
        assert_eq!(k.answer(down(A, CMD)).said, Some(Key::Act(Act::Quit)));
        assert_eq!(k.answer(down(Q, CMD)).said, None);
        // One that types none of them has none.
        assert_eq!(Letters::found(|_| None), Letters([Letters::NOWHERE; 4]));
    }

    #[test]
    fn recording_says_what_was_pressed_and_keeps_it() {
        let k = Keys { recording: true, ..Keys::default() };
        assert_eq!(k.answer(down(TAB, ALT)), Answer { keep: true, said: Some(Key::Recorded { flags: ALT, key: TAB }), open: false });
        assert!(k.answer(Seen::Up { code: TAB }).keep);
    }

    #[test]
    fn what_cannot_be_done_to_a_row() {
        assert!(!Act::Quit.fits("com.apple.finder", false) && Act::Quit.fits("com.apple.Safari", true));
        assert!(!Act::Close.fits("com.apple.Safari", true) && Act::Hide.fits("com.apple.finder", true));
    }
}
