//! The system's own ⌘Tab, which Tabflip takes while it answers it, and
//! gives back whatever becomes of Tabflip.
//!
//! The system keeps the choice past the life of the app that made it, so a
//! Tabflip gone with ⌘Tab taken leaves a Mac with none: the worst it can do
//! to a person. Each way it can go gives it back:
//!
//! - quit, a signal, a panic: this process, on its way out;
//! - a crash, `kill -9`, Force Quit: the guard, a copy of the binary with
//!   one thing to do. It waits on a pipe whose other end only Tabflip holds,
//!   takes no time while it waits, and hears the pipe close whatever closed
//!   it. A crash is not handled in the process that crashed: the call to the
//!   window server may wait there for a lock nobody will let go of;
//! - alive and not answering: the key tap, on a thread of its own, when a
//!   press comes and the one before it was never heard (`tap.rs`). It asks
//!   the guard, for the same reason;
//! - Accessibility taken away: the controller (`Controller::lost`).
//!
//! A probe copy, one with a `TABFLIP_HOME`, and a Tabflip run for a word in
//! a terminal (`--list`) never touch it: the person's own has it.

use std::io::{Read as _, Write as _};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;

/// The argument that makes this binary the guard.
pub const GUARD: &str = "--give-back";

/// This copy leaves ⌘Tab, the keyboard and the person's windows alone.
static LETS_BE: AtomicBool = AtomicBool::new(true);
/// It is taken, as far as is known here.
static TAKEN: AtomicBool = AtomicBool::new(false);
static KEEPER: Mutex<Option<Child>> = Mutex::new(None);
/// The pipe to the guard, for a thread that may take no lock; -1 for none.
static PIPE: AtomicI32 = AtomicI32::new(-1);

/// What the guard is told: that all is well and it may go, and that
/// Tabflip lives and does not answer.
const WELL: u8 = b'.';
const HUNG: u8 = b'!';

/// Said once, first thing in `main`, by the Tabflip that is to have it.
pub fn is_the_persons() {
    LETS_BE.store(super::behind() || std::env::var_os("TABFLIP_HOME").is_some(), Ordering::Relaxed);
}

pub fn lets_be() -> bool {
    LETS_BE.load(Ordering::Relaxed)
}

/// Whether another app's window may be acted on: never by a probe copy, but
/// on the apps `TABFLIP_ONLY` names, made for the trying.
pub fn may_act() -> bool {
    !lets_be() || std::env::var_os("TABFLIP_ONLY").is_some()
}

pub fn taken() -> bool {
    TAKEN.load(Ordering::Relaxed)
}

/// Taken from the system, with the guard set first. False when the system
/// would not.
pub fn take() -> bool {
    set_guard();
    if lets_be() {
        return true;
    }
    let ok = super::private::set_system_switcher(false);
    TAKEN.store(ok, Ordering::Relaxed);
    if !ok {
        // Half of it may have gone.
        super::private::set_system_switcher(true);
    }
    ok
}

/// Given back, from anywhere: a signal's handler calls it too, so it takes
/// no lock.
pub fn give_back() {
    TAKEN.store(false, Ordering::Relaxed);
    if !lets_be() {
        super::private::set_system_switcher(true);
    }
}

/// Given back by the guard while this process does not answer: a byte down
/// the pipe, which waits for nothing.
pub fn give_back_from_outside() {
    extern "C" {
        fn write(fd: i32, bytes: *const std::ffi::c_void, n: usize) -> isize;
    }
    let pipe = PIPE.load(Ordering::Relaxed);
    if pipe >= 0 && unsafe { write(pipe, std::ptr::from_ref(&HUNG).cast(), 1) } == 1 {
        TAKEN.store(false, Ordering::Relaxed);
    } else {
        give_back();
    }
}

/// Given back in order, at quit or for another shortcut: the guard is let go.
pub fn done_with() {
    give_back();
    PIPE.store(-1, Ordering::Relaxed);
    let keeper = KEEPER.lock().ok().and_then(|mut k| k.take());
    if let Some(mut child) = keeper {
        if let Some(mut pipe) = child.stdin.take() {
            let _ = pipe.write_all(&[WELL]);
        }
        std::thread::spawn(move || child.wait());
    }
}

/// The guard, one while ⌘Tab is taken. In a group of its own: the system
/// ends what is left of an app's group with the app.
fn set_guard() {
    use std::os::fd::AsRawFd as _;
    use std::os::unix::process::CommandExt as _;
    let Ok(mut keeper) = KEEPER.lock() else { return };
    if keeper.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) {
        return;
    }
    let made = std::env::current_exe().and_then(|exe| Command::new(exe).arg(GUARD).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn());
    match made {
        Ok(child) => {
            PIPE.store(child.stdin.as_ref().map_or(-1, |p| p.as_raw_fd()), Ordering::Relaxed);
            *keeper = Some(child);
        }
        Err(e) => super::log(format_args!("no guard for the system's ⌘Tab: {e}")),
    }
}

/// The guard's whole life.
pub fn guard() {
    let mut said = [0u8; 1];
    loop {
        match std::io::stdin().read(&mut said) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Ok(1) if said[0] == HUNG => {
                super::log(format_args!("guard: Tabflip does not answer, the system's ⌘Tab given back"));
                give_back();
            }
            Ok(n) if n > 0 => return,
            _ => break,
        }
    }
    super::log(format_args!("guard: Tabflip is gone, the system's ⌘Tab given back"));
    give_back();
}

/// Given back when Tabflip is ended by a signal or a panic, as at quit.
pub fn restore_on_exit() {
    extern "C" fn on_signal(sig: i32) {
        give_back();
        extern "C" {
            fn _exit(code: i32) -> !;
        }
        unsafe { _exit(128 + sig) }
    }
    extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // Looked up now: a signal's handler is no place to look a name up.
    super::private::ready();
    const SIGHUP: i32 = 1;
    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    for sig in [SIGHUP, SIGINT, SIGTERM] {
        unsafe { signal(sig, on_signal) };
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        give_back();
        previous(info);
    }));
}
