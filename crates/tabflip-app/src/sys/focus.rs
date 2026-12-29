//! One window brought to the front with the keyboard in it, or an app that
//! has none.

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

use super::ax::Element;
use super::windows::Window;

pub fn focus(w: &Window) {
    // Brought to the front, it would take the keyboard.
    if !super::switcher::may_act() || super::behind() {
        return;
    }
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(w.pid);
    if w.app_hidden {
        if let Some(app) = &app {
            app.unhide();
        }
    }
    if let Some(window) = w.element.as_ref().filter(|_| w.minimized) {
        window.set_bool("AXMinimized", false);
    }
    // The window server's way first: it makes this window the key one even
    // though Tabflip, a background app, asks. macOS 14's cooperative
    // activation lets an app in front decline the public request.
    let fronted = (w.alone || w.id.is_some()) && super::private::bring_to_front(w.pid, w.id);
    if let Some(window) = &w.element {
        window.perform("AXRaise");
        window.set_bool("AXMain", true);
        if let Some(el) = Element::app(w.pid) {
            el.set_element("AXFocusedWindow", window);
        }
    }
    // An app with no window here may have one on another desktop, which the
    // public call goes to.
    if !fronted || w.alone {
        if let Some(app) = &app {
            #[allow(deprecated)]
            app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
        }
    }
}
