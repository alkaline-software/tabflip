//! Everything that talks to macOS. The rest of the app sees plain Rust.

pub mod act;
pub mod ax;
pub mod focus;
pub mod keyboard;
pub mod private;
pub mod status_item;
pub mod switcher;
pub mod tap;
pub mod windows;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSView, NSWindow};

/// A line in `~/Library/Logs/tabflip-dev.log`, in debug builds only: what
/// the switcher did and how long it took, for a dev build being tried. A
/// probe copy writes in its own home (`dev.log`).
pub fn log(line: std::fmt::Arguments) {
    if cfg!(debug_assertions) {
        use std::io::Write as _;
        let path = match std::env::var_os("TABFLIP_HOME") {
            Some(home) => std::path::PathBuf::from(home).join("dev.log"),
            None => match dirs::home_dir() {
                Some(dir) => dir.join("Library/Logs/tabflip-dev.log"),
                None => return,
            },
        };
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            let _ = writeln!(f, "{}.{:03} {line}", t.as_secs() % 100_000, t.subsec_millis());
        }
    }
}

/// The bundle this process runs from, by its identifier.
pub fn bundle_id() -> Option<String> {
    Some(objc2_foundation::NSBundle::mainBundle().bundleIdentifier()?.to_string())
}

/// The entry the system keeps for this app under Accessibility,
/// forgotten (`tccutil reset`), so the next question makes a fresh one.
/// The system binds a grant to the app's signature: an entry made for a
/// copy signed otherwise (an earlier build) shows as on in System
/// Settings and counts for nothing, and switching it off and on changes
/// nothing; only removing it and granting again does, which is what the
/// person had to do by hand before Allow did this. Nothing to forget is
/// not an error.
pub fn forget_trust() {
    if switcher::lets_be() {
        return;
    }
    let Some(id) = bundle_id() else { return };
    let out = std::process::Command::new("/usr/bin/tccutil").args(["reset", "Accessibility", &id]).output();
    log(format_args!("forget_trust {id}: {:?}", out.map(|o| String::from_utf8_lossy(&o.stderr).trim().to_string())));
}

/// The menu of that name is the one the system lists the open windows in.
/// gpui names it by the English word alone.
pub fn name_window_menu(name: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    if let Some(menu) = menu_named(name, mtm) {
        objc2_app_kit::NSApplication::sharedApplication(mtm).setWindowsMenu(Some(&menu));
    }
}

/// The menu of that name is the system's Help menu, which has a search of
/// every menu at its head.
pub fn name_help_menu(name: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    if let Some(menu) = menu_named(name, mtm) {
        objc2_app_kit::NSApplication::sharedApplication(mtm).setHelpMenu(Some(&menu));
    }
}

fn menu_named(name: &str, mtm: MainThreadMarker) -> Option<objc2::rc::Retained<objc2_app_kit::NSMenu>> {
    objc2_app_kit::NSApplication::sharedApplication(mtm).mainMenu()?.itemWithTitle(&objc2_foundation::NSString::from_str(name))?.submenu()
}

/// The settings page in System Settings where Accessibility is granted.
pub const ACCESSIBILITY_SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/// Whether the system's settings call Accessibility's list Device Control
/// and Data Access, as they do from macOS 27, so the row says the name a
/// person will look for there.
pub fn device_control() -> bool {
    objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion().majorVersion >= 27
}

/// Whether a script's copy stays out of the person's way (`TABFLIP_BEHIND`,
/// with a probe's steps or its picture): its windows past the screen's edge,
/// no icon in the Dock or the menu bar, and the keyboard left where it is. It
/// lets the Mac be whatever else it is told (`switcher::lets_be`).
pub fn behind() -> bool {
    let set = |name| std::env::var_os(name).is_some();
    set("TABFLIP_BEHIND") && ["TABFLIP_GO", "TABFLIP_LIST", "TABFLIP_SHOT", "TABFLIP_SHOT_SETTINGS", "TABFLIP_DEMO_LOOP"].into_iter().any(set)
}

/// Said once at launch, before any window: what a copy out of the person's
/// way never does, whoever asks it to (`behind`). The system lets it come to
/// the front in no way, and gpui's windows are not put on the screen, into
/// the Dock or over the whole screen by gpui: one shows only once it is
/// placed past the edge (`out_of_sight`).
pub fn stay_behind() {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::sel;
    if !behind() {
        return;
    }
    extern "C-unwind" fn nothing(_: &AnyObject, _: Sel, _: *mut AnyObject) {}
    for class in [c"GPUIWindow", c"GPUIPanel"].into_iter().filter_map(AnyClass::get) {
        for asked in [sel!(orderFront:), sel!(makeKeyAndOrderFront:), sel!(miniaturize:), sel!(zoom:), sel!(toggleFullScreen:)] {
            // SAFETY: each takes the sender alone and answers nothing, as its
            // type says ("v@:@"), and no window of the class is made yet.
            unsafe { objc2::ffi::class_addMethod(std::ptr::from_ref(class).cast_mut(), asked, std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject), Imp>(nothing), c"v@:@".as_ptr()) };
        }
    }
}

/// A window of a copy out of the person's way on the screen, all of it but a
/// strip a point wide past the edge of the screen farthest right: the system
/// draws no window that is wholly out of sight.
pub fn out_of_sight(native: &NSWindow) {
    native.setIgnoresMouseEvents(true);
    let Some(corner) = far_corner() else { return };
    // Put on the screen, a window past its edge is brought back whole into
    // it by the system: it is clear until it is put past the edge again, and
    // never shows if it did not go.
    native.setAlphaValue(0.);
    native.setFrameTopLeftPoint(corner);
    native.orderFrontRegardless();
    native.setFrameTopLeftPoint(corner);
    if native.frame().origin.x < corner.x {
        eprintln!("tabflip: a window would not go out of sight, and is not shown");
        return native.orderOut(None);
    }
    native.setAlphaValue(1.);
}

/// Where such a window has its top left: the foot of the farthest screen's
/// right edge, a point in from both.
pub fn far_corner() -> Option<objc2_foundation::NSPoint> {
    let screens = objc2_app_kit::NSScreen::screens(MainThreadMarker::new()?);
    let far = screens.iter().map(|s| s.frame()).max_by(|a, b| (a.origin.x + a.size.width).total_cmp(&(b.origin.x + b.size.width)))?;
    Some(objc2_foundation::NSPoint::new(far.origin.x + far.size.width - 1., far.origin.y + 1.))
}

fn ns_window(window: &gpui::Window) -> Option<objc2::rc::Retained<NSWindow>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    let view = unsafe { (handle.ns_view.as_ptr() as *const NSView).as_ref() }?;
    view.window()
}

/// The window kept over every other app's, for a probe: one behind them has
/// no frames, and a picture of it is of the last it drew. Or out of the
/// person's sight (`behind`).
pub fn keep_on_top(window: &gpui::Window) {
    if let Some(native) = ns_window(window) {
        native.setLevel(objc2_app_kit::NSFloatingWindowLevel);
        if behind() {
            out_of_sight(&native);
        }
    }
}

/// The window server's number for a window of our own.
pub fn window_number(window: &gpui::Window) -> Option<u32> {
    u32::try_from(ns_window(window)?.windowNumber()).ok()
}

/// A window of our own by its number: whether it is in the Dock, and out of it again.
pub fn minimized(number: u32) -> bool {
    own_window(number).is_some_and(|w| w.isMiniaturized())
}

pub fn bring_back(number: u32) {
    if let Some(w) = own_window(number) {
        w.deminiaturize(None);
    }
}

fn own_window(number: u32) -> Option<objc2::rc::Retained<NSWindow>> {
    objc2_app_kit::NSApplication::sharedApplication(MainThreadMarker::new()?).windowWithWindowNumber(number as isize)
}

/// A message each time Accessibility's list changes, for any app: the
/// system's own notice, so nothing asks over and over.
pub fn trust_changes() -> futures::channel::mpsc::UnboundedReceiver<()> {
    distributed("com.apple.accessibility.api")
}

/// A message each time another keyboard is chosen, whose letters may be on
/// other keys.
pub fn keyboard_changes() -> futures::channel::mpsc::UnboundedReceiver<()> {
    distributed("com.apple.Carbon.TISNotifySelectedKeyboardInputSourceChanged")
}

/// A message each time the system tells every app of `name`, for the app's
/// life.
fn distributed(name: &str) -> futures::channel::mpsc::UnboundedReceiver<()> {
    use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSOperationQueue, NSString};
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
        let _ = tx.unbounded_send(());
    });
    let center = NSDistributedNotificationCenter::defaultCenter();
    let observer = unsafe { center.addObserverForName_object_queue_usingBlock(Some(&NSString::from_str(name)), None, Some(&NSOperationQueue::mainQueue()), &block) };
    std::mem::forget(observer);
    rx
}

/// A message each time another app comes to the front, for the windows
/// it is remembered to have used.
pub fn activations() -> futures::channel::mpsc::UnboundedReceiver<()> {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
    use objc2_foundation::NSNotification;
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
        let _ = tx.unbounded_send(());
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let observer = unsafe { center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &block) };
    std::mem::forget(observer);
    rx
}

/// A message each time an app is gone, hidden or shown again, or a window watched is closed or put away (`ax::Watch`): what the
/// list shows may have changed.
pub fn changes() -> futures::channel::mpsc::UnboundedReceiver<()> {
    use objc2_app_kit::{NSWorkspace, NSWorkspaceDidHideApplicationNotification, NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceDidUnhideApplicationNotification};
    use objc2_foundation::NSNotification;
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = CHANGES.set(tx);
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| changed());
    for name in unsafe { [NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceDidHideApplicationNotification, NSWorkspaceDidUnhideApplicationNotification] } {
        std::mem::forget(unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) });
    }
    rx
}

static CHANGES: std::sync::OnceLock<futures::channel::mpsc::UnboundedSender<()>> = std::sync::OnceLock::new();
static FOCUSES: std::sync::OnceLock<futures::channel::mpsc::UnboundedSender<()>> = std::sync::OnceLock::new();

/// A message each time another window of the app in front takes the keyboard
/// (`ax::Watch::focus`).
pub fn focuses() -> futures::channel::mpsc::UnboundedReceiver<()> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let _ = FOCUSES.set(tx);
    rx
}

/// What it calls.
pub fn focus_changed() {
    if let Some(tx) = FOCUSES.get() {
        let _ = tx.unbounded_send(());
    }
}

/// What a change calls. The controller asks whether a round is on.
pub fn changed() {
    if let Some(tx) = CHANGES.get() {
        let _ = tx.unbounded_send(());
    }
}

/// Where the pointer is in a window of ours, in points from its top left,
/// though it be outside. For one out of the person's way it is where a
/// script's own events left it.
pub fn pointer_in(window: &gpui::Window) -> (f32, f32) {
    match ns_window(window).filter(|_| !behind()) {
        Some(native) => {
            let at = native.mouseLocationOutsideOfEventStream();
            (at.x as f32, (native.frame().size.height - at.y) as f32)
        }
        None => (window.mouse_position().x.into(), window.mouse_position().y.into()),
    }
}

/// The switcher's panel put on screen at the start of a round, at the size it has, still clear and letting the pointer through, so its frames are running by the time the list shows (`Panel::ready`).
pub fn ready_panel(window: &gpui::Window) {
    let Some(native) = ns_window(window) else { return };
    let size = native.frame().size;
    native.setIgnoresMouseEvents(true);
    place_panel(window, size.width, size.height);
}

/// The switcher's panel placed: `size` points, centered on the screen
/// under the pointer, and shown over everything without taking the
/// keyboard, the pointer's to hover and click.
pub fn show_panel(window: &gpui::Window, width: f64, height: f64) {
    if let Some(native) = ns_window(window) {
        native.setIgnoresMouseEvents(false);
    }
    place_panel(window, width, height);
}

/// The panel at `size` points, centered on the screen under the pointer, over everything. It moves with whatever Space is showing, full-screen ones included.
fn place_panel(window: &gpui::Window, width: f64, height: f64) {
    use objc2_app_kit::{NSEvent, NSScreen, NSWindowCollectionBehavior};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    let (Some(native), Some(mtm)) = (ns_window(window), MainThreadMarker::new()) else {
        log(format_args!("place_panel: no native window"));
        return;
    };
    let at = NSEvent::mouseLocation();
    let screens = NSScreen::screens(mtm);
    let inside = |f: NSRect| at.x >= f.origin.x && at.x < f.origin.x + f.size.width && at.y >= f.origin.y && at.y < f.origin.y + f.size.height;
    let Some(screen) = screens.iter().find(|s| inside(s.frame())).or_else(|| screens.firstObject()) else { return };
    let area = screen.visibleFrame();
    let origin = NSPoint::new(area.origin.x + (area.size.width - width) / 2., area.origin.y + (area.size.height - height) / 2. + area.size.height * 0.08);
    native.setFrame_display(NSRect::new(origin, NSSize::new(width, height)), true);
    native.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle);
    native.setHidesOnDeactivate(false);
    native.setHasShadow(false);
    if behind() {
        return out_of_sight(&native);
    }
    native.orderFrontRegardless();
}

/// The panel made `height` points tall with its top where it is: the list grew or shrank while it is up.
pub fn resize_panel(window: &gpui::Window, height: f64) {
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    let Some(native) = ns_window(window) else { return };
    let was = native.frame();
    let origin = NSPoint::new(was.origin.x, was.origin.y + was.size.height - height);
    native.setFrame_display(NSRect::new(origin, NSSize::new(was.size.width, height)), true);
}

/// How far it is from the panel's top to the foot of what its screen shows.
/// One out of the person's way stands on no screen, and has the whole of one.
pub fn room_under(window: &gpui::Window) -> f64 {
    if behind() {
        return screen_height();
    }
    let Some(native) = ns_window(window) else { return 0. };
    let (frame, screen) = (native.frame(), native.screen());
    screen.map_or(frame.size.height, |s| frame.origin.y + frame.size.height - s.visibleFrame().origin.y)
}

pub fn hide_panel(window: &gpui::Window) {
    if let Some(native) = ns_window(window) {
        native.orderOut(None);
    }
}

/// The height of the screen under the pointer, for the longest the list
/// may be.
pub fn screen_height() -> f64 {
    use objc2_app_kit::{NSEvent, NSScreen};
    let Some(mtm) = MainThreadMarker::new() else { return 800. };
    let at = NSEvent::mouseLocation();
    NSScreen::screens(mtm)
        .iter()
        .find(|s| {
            let f = s.frame();
            at.x >= f.origin.x && at.x < f.origin.x + f.size.width && at.y >= f.origin.y && at.y < f.origin.y + f.size.height
        })
        .map(|s| s.visibleFrame().size.height)
        .unwrap_or(800.)
}

/// Every other Tabflip running as an app, the release's or the build's,
/// asked to quit, and made to if it is still there a few seconds on: two
/// would each take the shortcut. The one opened last stays. Whether any
/// was found is returned: a quitting copy gives the system its ⌘Tab back
/// (`on_app_quit`), after this one may have taken it, so the caller
/// applies the shortcut again once they are gone.
pub fn end_other_tabflips() -> bool {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    let me = std::process::id() as i32;
    let mut others = Vec::new();
    for id in ["com.alkalinesoftware.tabflip", "com.alkalinesoftware.tabflip.dev"] {
        for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id)).iter() {
            let pid = app.processIdentifier();
            if pid != me && pid > 0 {
                app.terminate();
                others.push(pid);
            }
        }
    }
    if others.is_empty() {
        return false;
    }
    log(format_args!("ending other tabflips: {others:?}"));
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        for pid in others {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
                if !app.isTerminated() {
                    app.forceTerminate();
                }
            }
        }
    });
    true
}

/// No Dock icon and no menu at the screen's top: an app of the menu bar.
/// gpui makes every app a regular one as it starts, over the bundle's
/// `LSUIElement`, so this is said again after it.
pub fn stay_in_menu_bar() {
    in_dock(false);
}

/// In the Dock and the app switcher while Settings are open, as any app
/// with a window is, so the window is found again once another app covers
/// it; back to the menu bar alone when it closes. A copy out of the person's
/// way is of a kind the system never brings to the front.
pub fn in_dock(on: bool) {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    let Some(mtm) = MainThreadMarker::new() else { return };
    let policy = match on {
        _ if behind() => NSApplicationActivationPolicy::Prohibited,
        true => NSApplicationActivationPolicy::Regular,
        false => NSApplicationActivationPolicy::Accessory,
    };
    NSApplication::sharedApplication(mtm).setActivationPolicy(policy);
}

/// Whether Tabflip opens when the person logs in, as System Settings'
/// Login Items lists it.
pub fn launches_at_login() -> bool {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

pub fn set_launch_at_login(on: bool) -> Result<(), String> {
    if behind() {
        eprintln!("tabflip: opens at login: {on}");
        return Ok(());
    }
    use objc2_service_management::SMAppService;
    let service = unsafe { SMAppService::mainAppService() };
    let done = unsafe { if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
    done.map_err(|e| e.localizedDescription().to_string())
}

// The window's language. On a Mac an app's language is its own
// `AppleLanguages` in its defaults, which System Settings, Language &
// Region, Applications writes. Tabflip's setting is the same one.
mod languages {
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSBundle, NSString, NSUserDefaults};

    const KEY: &str = "AppleLanguages";

    /// `AppleLanguages` as one domain of the defaults has it, alone: not
    /// the search list's, which falls back from the app's to the system's.
    fn list(domain: &str) -> Vec<String> {
        let defaults = NSUserDefaults::standardUserDefaults();
        let Some(dict) = defaults.persistentDomainForName(&NSString::from_str(domain)) else { return Vec::new() };
        let Some(value) = dict.objectForKey(&NSString::from_str(KEY)) else { return Vec::new() };
        let Ok(all) = value.downcast::<NSArray>() else { return Vec::new() };
        all.iter().filter_map(|o| o.downcast::<NSString>().ok().map(|s| s.to_string())).collect()
    }

    pub fn system() -> Vec<String> {
        list("NSGlobalDomain")
    }

    pub fn own() -> Option<String> {
        let id = NSBundle::mainBundle().bundleIdentifier()?;
        list(&id.to_string()).into_iter().next()
    }

    pub fn set_own(code: Option<&str>) {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(KEY);
        match code {
            Some(code) => {
                let one = NSArray::from_retained_slice(&[NSString::from_str(code)]);
                let one: &AnyObject = &one;
                unsafe { defaults.setObject_forKey(Some(one), &key) };
            }
            None => defaults.removeObjectForKey(&key),
        }
    }
}

/// The system's preferred languages, in its order, apart from any the
/// app was given of its own; the locale's when the defaults name none.
pub fn system_languages() -> Vec<String> {
    let all = languages::system();
    if !all.is_empty() {
        return all;
    }
    objc2_foundation::NSLocale::preferredLanguages().iter().map(|s| s.to_string()).collect()
}

/// The language the app was given of its own, if any: by Tabflip's
/// setting or by System Settings.
pub fn own_language() -> Option<String> {
    languages::own()
}

/// The app given a language of its own (a bundle's code, `zh-Hans`), or
/// none, to follow the system's. A probe copy's choice is its settings' alone:
/// the defaults are the person's.
pub fn set_own_language(code: Option<&str>) {
    if switcher::lets_be() {
        return;
    }
    languages::set_own(code);
}

/// The window hears of the pointer only where the window is what the
/// pointer is over. AppKit sends every move to the active window, wherever
/// the pointer is, and what opens from another app's menu bar icon (a
/// calendar, a list) does not take that from it: with the pointer on such
/// a panel, what lay under it in the window lit up and showed its label.
/// The window server is asked which window is in front at that point, of
/// any app. When it is not this one the window is told once that the
/// pointer is far outside it, and nothing more until it is back. A move
/// with a button down is another event, and a drag goes on.
pub fn hover_only_in_sight() {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSWindow};
    use objc2_foundation::NSPoint;
    use std::ptr::NonNull;
    thread_local! {
        /// The window last told so, by its number.
        static TOLD: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    }
    let seen = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        let as_it_is = event.as_ptr();
        let Some(mtm) = objc2::MainThreadMarker::new() else { return as_it_is };
        let event = unsafe { event.as_ref() };
        let Some(window) = event.window(mtm) else { return as_it_is };
        let (ours, at) = (window.windowNumber(), window.convertPointToScreen(event.locationInWindow()));
        if NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(at, 0, mtm) == ours {
            TOLD.set(0);
            return as_it_is;
        }
        if TOLD.replace(ours) == ours {
            return std::ptr::null_mut();
        }
        let out = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::MouseMoved,
            NSPoint::new(-10000., -10000.),
            event.modifierFlags(),
            event.timestamp(),
            ours,
            None,
            0,
            0,
            0.,
        );
        out.map_or(as_it_is, Retained::autorelease_return)
    });
    // Kept for as long as the app runs.
    std::mem::forget(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::MouseMoved, &seen) });
}
/// Whether the system has a font family of this name, asked for that family alone. On the main thread; elsewhere it is not asked, and the caller lists the families.
pub fn has_font_family(name: &str) -> Option<bool> {
    let mtm = MainThreadMarker::new()?;
    let fonts = objc2_app_kit::NSFontManager::sharedFontManager(mtm);
    Some(fonts.availableMembersOfFontFamily(&objc2_foundation::NSString::from_str(name)).is_some())
}

/// Open a URL in the app the system gives it to: whether one took it. A probe
/// copy opens nothing, and says what it would.
pub fn open_url(url: &str) -> bool {
    if switcher::lets_be() {
        eprintln!("tabflip: opens {url}");
        return true;
    }
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    NSURL::URLWithString(&NSString::from_str(url)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}

/// Open a file in the app the system gives it to: whether one took it. As
/// `open_url`.
pub fn open_path(path: &std::path::Path) -> bool {
    if switcher::lets_be() {
        eprintln!("tabflip: opens {}", path.display());
        return true;
    }
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    NSWorkspace::sharedWorkspace().openURL(&NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy())))
}

/// A picture of one of the app's own windows, written to `path` as a PNG,
/// for looking at the panel from a script (`TABFLIP_SHOT`). A process may
/// capture its own windows without Screen Recording access.
/// `CGWindowListCreateImage` is looked up by name: newer SDKs mark it
/// unavailable, while the function is still there.
pub fn shoot_window(window: &gpui::Window, path: &std::path::Path) -> Result<(), String> {
    use std::ffi::{c_char, c_void, CString};
    use std::os::unix::ffi::OsStrExt;

    #[repr(C)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    type Capture = unsafe extern "C" fn(Rect, u32, u32, u32) -> *mut c_void;
    #[link(name = "ImageIO", kind = "framework")]
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn CFURLCreateFromFileSystemRepresentation(alloc: *const c_void, path: *const u8, len: isize, is_dir: u8) -> *mut c_void;
        fn CFStringCreateWithCString(alloc: *const c_void, text: *const c_char, encoding: u32) -> *mut c_void;
        fn CGImageDestinationCreateWithURL(url: *mut c_void, kind: *mut c_void, count: usize, options: *const c_void) -> *mut c_void;
        fn CGImageDestinationAddImage(dest: *mut c_void, image: *mut c_void, properties: *const c_void);
        fn CGImageDestinationFinalize(dest: *mut c_void) -> u8;
        fn CFRelease(obj: *mut c_void);
    }

    let number = ns_window(window).ok_or("no window")?.windowNumber();
    let bytes = path.as_os_str().as_bytes();
    unsafe {
        let capture = dlsym(-2isize as *mut c_void, c"CGWindowListCreateImage".as_ptr());
        if capture.is_null() {
            return Err("this system has no CGWindowListCreateImage".into());
        }
        let capture: Capture = std::mem::transmute(capture);
        let null = Rect { x: f64::INFINITY, y: f64::INFINITY, w: 0.0, h: 0.0 };
        // Only this window, its own bounds, without the system's shadow.
        let image = capture(null, 1 << 3, number as u32, 1);
        if image.is_null() {
            return Err("the window could not be captured".into());
        }
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize, 0);
        let png = CString::new("public.png").unwrap();
        let kind = CFStringCreateWithCString(std::ptr::null(), png.as_ptr(), 0x0800_0100);
        let dest = CGImageDestinationCreateWithURL(url, kind, 1, std::ptr::null());
        let written = if dest.is_null() {
            false
        } else {
            CGImageDestinationAddImage(dest, image, std::ptr::null());
            let ok = CGImageDestinationFinalize(dest) != 0;
            CFRelease(dest);
            ok
        };
        CFRelease(kind);
        CFRelease(url);
        CFRelease(image);
        if written { Ok(()) } else { Err(format!("could not write {}", path.display())) }
    }
}
