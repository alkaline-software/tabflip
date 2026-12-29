//! The keyboard, seen in every app: an event tap on a thread of its own.
//!
//! Every key and click in the session waits for the tap to answer, so it runs on its own run loop, never the main one: there it waited for each frame the app drew, and the app's frames held up every keystroke on the Mac. The tap only matches and forwards; anything slow happens in the app.
//! It keeps from the app in front the shortcut's key (and ` with the
//! shortcut's modifiers, which goes back, as ⇧ does), and while the
//! switcher is open every key, so Tab, the arrows and Esc move through the
//! list and do nothing else. Modifiers always pass, so every app agrees on
//! what is held.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use tabflip_core::keys::{Key, Keys, Letters, Seen};
use tabflip_core::shortcut::Shortcut;

/// What the tap tells the app.
#[derive(Debug, Clone, Copy)]
pub enum Told {
    /// A key of the switcher's, and when it was pressed.
    Key(Key, Instant),
    /// The tap sees nothing more, and could not be switched on again.
    Off,
}

/// A press this long after one the app has not heard yet finds the app hung.
const HUNG: Duration = Duration::from_secs(2);

type Ref = *mut c_void;
type TapCallback = extern "C" fn(proxy: Ref, kind: u32, event: Ref, info: Ref) -> Ref;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: TapCallback, info: Ref) -> Ref;
    fn CGEventTapEnable(tap: Ref, enable: bool);
    fn CGEventTapIsEnabled(tap: Ref) -> bool;
    fn CGEventGetFlags(event: Ref) -> u64;
    fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFMachPortCreateRunLoopSource(alloc: Ref, port: Ref, order: isize) -> Ref;
    fn CFRunLoopGetCurrent() -> Ref;
    fn CFRunLoopAddSource(rl: Ref, source: Ref, mode: Ref);
    fn CFRunLoopRun();
    fn CFMachPortInvalidate(port: Ref);
    fn CFMachPortIsValid(port: Ref) -> bool;
    fn CFRelease(r: Ref);
    static kCFRunLoopCommonModes: Ref;
}

const SESSION_TAP: u32 = 1;
const HEAD_INSERT: u32 = 0;
const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS_CHANGED: u32 = 12;
const DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const DISABLED_BY_USER: u32 = 0xFFFF_FFFF;
const REPEAT_FIELD: u32 = 8;
const KEYCODE_FIELD: u32 = 9;

static PORT: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
/// The shortcut: its held modifiers above bit 16, its key below.
static SHORTCUT: AtomicU64 = AtomicU64::new(0);
/// The keys of `Letters`, sixteen bits each.
static LETTERS: AtomicU64 = AtomicU64::new(0);
/// When the shortcut was pressed and the app has not yet heard, in
/// milliseconds of the tap's own count, from 1; 0 once it has.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// The switcher is open: from the shortcut's press to its pick or cancel.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The key still down whose press was kept from the app in front;
/// `Letters::NOWHERE` for none.
static KEPT: AtomicU16 = AtomicU16::new(Letters::NOWHERE);
/// Settings is waiting for a shortcut to be pressed.
static RECORDING: AtomicBool = AtomicBool::new(false);

pub fn set_shortcut(s: Shortcut) {
    SHORTCUT.store(s.hold << 16 | s.key as u64, Ordering::Relaxed);
}

pub fn set_letters(l: Letters) {
    LETTERS.store(l.0.iter().fold(0, |all, code| all << 16 | *code as u64), Ordering::Relaxed);
}

/// The app hears the keys.
pub fn heard() {
    UNHEARD.store(0, Ordering::Relaxed);
}

/// Whether the switcher is open, as the tap has it.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

fn keys() -> Keys {
    let packed = SHORTCUT.load(Ordering::Relaxed);
    let letters = LETTERS.load(Ordering::Relaxed);
    Keys {
        shortcut: Shortcut { hold: packed >> 16, key: packed as u16 },
        letters: Letters([48, 32, 16, 0].map(|by| (letters >> by) as u16)),
        open: is_open(),
        recording: RECORDING.load(Ordering::Relaxed),
        kept: Some(KEPT.load(Ordering::Relaxed)).filter(|code| *code != Letters::NOWHERE),
    }
}

fn now() -> u64 {
    static FROM: OnceLock<Instant> = OnceLock::new();
    FROM.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

pub fn set_recording(on: bool) {
    RECORDING.store(on, Ordering::Relaxed);
}

/// The switcher closed for a reason of the app's (a click), so the tap
/// stops holding keys back.
pub fn closed() {
    OPEN.store(false, Ordering::Relaxed);
}

fn send(info: Ref, told: Told) {
    let tx = unsafe { &*(info as *const UnboundedSender<Told>) };
    let _ = tx.unbounded_send(told);
}

extern "C" fn seen(_proxy: Ref, kind: u32, event: Ref, info: Ref) -> Ref {
    let seen = match kind {
        DISABLED_BY_TIMEOUT | DISABLED_BY_USER => {
            let port = PORT.load(Ordering::Relaxed);
            if !port.is_null() && !revive() {
                send(info, Told::Off);
            }
            return event;
        }
        KEY_DOWN => Seen::Down {
            code: unsafe { CGEventGetIntegerValueField(event, KEYCODE_FIELD) } as u16,
            flags: unsafe { CGEventGetFlags(event) },
            repeat: unsafe { CGEventGetIntegerValueField(event, REPEAT_FIELD) } != 0,
        },
        KEY_UP => Seen::Up { code: unsafe { CGEventGetIntegerValueField(event, KEYCODE_FIELD) } as u16 },
        FLAGS_CHANGED => Seen::Flags(unsafe { CGEventGetFlags(event) }),
        _ => return event,
    };
    let keys = keys();
    let answer = keys.answer(seen);
    if let Some(key) = answer.said {
        if !keys.open && matches!(key, Key::Trigger { .. }) {
            let (now, since) = (now(), UNHEARD.load(Ordering::Relaxed));
            if since != 0 && now.saturating_sub(since) > HUNG.as_millis() as u64 {
                // The app hangs with the system's ⌘Tab taken: the system has
                // it back, and this key, until the app hears again
                // (`Controller::key`).
                super::switcher::give_back_from_outside();
                return event;
            }
            if since == 0 {
                UNHEARD.store(now, Ordering::Relaxed);
            }
        }
        send(info, Told::Key(key, Instant::now()));
    }
    if answer.open != keys.open {
        OPEN.store(answer.open, Ordering::Relaxed);
    }
    match seen {
        Seen::Down { code, repeat: false, .. } => KEPT.store(if answer.keep { code } else { Letters::NOWHERE }, Ordering::Relaxed),
        Seen::Up { code } if keys.kept == Some(code) => KEPT.store(Letters::NOWHERE, Ordering::Relaxed),
        _ => {}
    }
    if answer.keep { std::ptr::null_mut() } else { event }
}

/// The tap switched on again where there is one: whether keys are seen. Off
/// and not to be switched on, Accessibility was taken away.
pub fn revive() -> bool {
    let port = PORT.load(Ordering::Relaxed);
    !port.is_null()
        && unsafe { CFMachPortIsValid(port) }
        && unsafe {
            CGEventTapEnable(port, true);
            CGEventTapIsEnabled(port)
        }
}

/// The tap of a grant since taken away let go of, so a new one can be made.
/// Its thread ends with it.
pub fn end() {
    let port = PORT.swap(std::ptr::null_mut(), Ordering::Relaxed);
    OPEN.store(false, Ordering::Relaxed);
    if !port.is_null() {
        unsafe {
            CGEventTapEnable(port, false);
            CFMachPortInvalidate(port);
        }
    }
}

/// The tap, on a thread of its own for the app's life, or None when the system refuses it: Accessibility is not granted. A probe copy never has one. The tap is made here, so the answer is known at once, and its port is served by the thread's run loop.
pub fn start() -> Option<UnboundedReceiver<Told>> {
    if super::switcher::lets_be() || !PORT.load(Ordering::Relaxed).is_null() {
        return None;
    }
    let (tx, rx) = unbounded();
    let mask = [KEY_DOWN, KEY_UP, FLAGS_CHANGED].iter().fold(0u64, |m, t| m | 1 << t);
    let info = Box::into_raw(Box::new(tx)) as Ref;
    let port = unsafe { CGEventTapCreate(SESSION_TAP, HEAD_INSERT, 0, mask, seen, info) };
    if port.is_null() {
        drop(unsafe { Box::from_raw(info as *mut UnboundedSender<Told>) });
        return None;
    }
    PORT.store(port, Ordering::Relaxed);
    // A CF object may be used from any thread; the pointer goes over as a number.
    let (port_at, info_at) = (port as usize, info as usize);
    heard();
    let served = std::thread::Builder::new().name("key tap".into()).spawn(move || unsafe {
        let port = port_at as Ref;
        let source = CFMachPortCreateRunLoopSource(std::ptr::null_mut(), port, 0);
        CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
        CFRelease(source);
        CGEventTapEnable(port, true);
        // It returns once the port is no more: let go of here (`end`), or
        // taken away.
        CFRunLoopRun();
        if PORT.load(Ordering::Relaxed) == port {
            send(info_at as Ref, Told::Off);
        }
    });
    if served.is_err() {
        unsafe { CGEventTapEnable(port, false) };
        PORT.store(std::ptr::null_mut(), Ordering::Relaxed);
        return None;
    }
    Some(rx)
}
