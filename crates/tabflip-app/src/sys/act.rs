//! What a letter does to a row while the list is up, as the same letter with
//! ⌘ does in the app: its own quit, which asks what it always asks, its own
//! hiding, its window's own close button and minimizing.

use objc2_app_kit::NSRunningApplication;
use tabflip_core::keys::Act;

use super::windows::Window;

/// Off the main thread: an app is asked, and may not answer.
pub fn act(what: Act, w: &Window) {
    if !super::switcher::may_act() {
        return;
    }
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(w.pid);
    match (what, &app, &w.element) {
        (Act::Quit, Some(app), _) => {
            app.terminate();
        }
        (Act::Hide, Some(app), _) => {
            if app.isHidden() {
                app.unhide();
            } else {
                app.hide();
            }
        }
        (Act::Close, _, Some(window)) => {
            if let Some(button) = window.element("AXCloseButton") {
                button.perform("AXPress");
            }
        }
        (Act::Minimize, _, Some(window)) => {
            let away = window.bool("AXMinimized").unwrap_or(false);
            window.set_bool("AXMinimized", !away);
        }
        _ => {}
    }
}
