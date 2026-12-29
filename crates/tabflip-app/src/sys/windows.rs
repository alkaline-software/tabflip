//! The windows to switch between: every app's windows on this Space, the
//! ones minimized or hidden with their app, and, as the system's ⌘Tab has
//! them, the apps with none of these.
//!
//! The apps are the ones the Dock shows (a regular activation policy). Each
//! is asked through Accessibility for its windows, their titles and
//! whether they are minimized. Which window is in front of which comes
//! from the window server's list of what is on screen, which gives window
//! numbers and owners without Screen Recording access; the titles are
//! Accessibility's, so that is the one permission Tabflip needs.

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

use tabflip_core::order::Place;

use super::ax::Element;

/// What makes a row the same one in the next look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Is {
    Window(u32),
    /// A window with no number, by its place among its app's.
    Unnumbered(i32, usize),
    App(i32),
}

/// A row of the list: a window, or an app with none (`alone`).
#[derive(Clone)]
pub struct Window {
    pub is: Is,
    pub pid: i32,
    pub id: Option<u32>,
    pub title: String,
    pub app_name: String,
    pub bundle_id: String,
    pub minimized: bool,
    pub app_hidden: bool,
    pub alone: bool,
    /// None for an app alone, and for Tabflip's own window.
    pub element: Option<Element>,
}

impl Window {
    pub fn place(&self) -> Place {
        if self.alone { Place::Alone(self.pid) } else { Place::Window { id: self.id, app: self.pid } }
    }

    /// An app with no window to show.
    pub fn alone(app: &App) -> Self {
        Self { is: Is::App(app.pid), pid: app.pid, id: None, title: String::new(), app_name: app.name.clone(), bundle_id: app.bundle_id.clone(), minimized: false, app_hidden: app.hidden, alone: true, element: None }
    }
}

/// The apps to ask, read on the main thread.
#[derive(Clone)]
pub struct App {
    pub pid: i32,
    pub name: String,
    pub bundle_id: String,
    pub hidden: bool,
}

/// The apps the Dock shows. Off the main thread: the system asks each process anew what it is, two hundred of them, once a turn of the run loop. A probe copy has those `TABFLIP_ONLY` names, by
/// their bundle ids with commas between, so a round is tried on windows made
/// for it and never on the person's.
pub fn apps() -> Vec<App> {
    let me = std::process::id() as i32;
    let only = super::switcher::lets_be().then(|| std::env::var("TABFLIP_ONLY").ok()).flatten();
    let workspace = NSWorkspace::sharedWorkspace();
    workspace
        .runningApplications()
        .iter()
        .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular && a.processIdentifier() != me && !a.isTerminated())
        .filter(|a| only.as_ref().is_none_or(|only| a.bundleIdentifier().is_some_and(|id| only.split(',').any(|o| o == id.to_string()))))
        .map(|a| App {
            pid: a.processIdentifier(),
            name: a.localizedName().map(|s| s.to_string()).unwrap_or_default(),
            bundle_id: a.bundleIdentifier().map(|s| s.to_string()).unwrap_or_default(),
            hidden: a.isHidden(),
        })
        .collect()
}

/// This thread's work is what a person's finger waits for: ahead of the rest of the machine's, on its fast cores.
pub fn waited_for() {
    extern "C" {
        fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
    }
    const USER_INTERACTIVE: u32 = 0x21;
    unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
}

/// Whether a process is there still: the kernel's word, in no time.
pub fn runs(pid: i32) -> bool {
    extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    const NO_SUCH_PROCESS: i32 = 3;
    // No signal is sent: 0 only asks.
    unsafe { kill(pid, 0) == 0 || std::io::Error::last_os_error().raw_os_error() != Some(NO_SUCH_PROCESS) }
}

/// Every window of `apps` worth switching to, in the order the apps
/// list them, and the apps that did not answer: one that hangs, or is held by
/// a motion of its own, has the windows it had. Each app is asked on a thread
/// of its own, so the whole takes as long as the slowest app, and no app
/// longer than the quarter-second limit per question. `held` are windows that
/// stay whatever the window server says of them: one just shown again is not
/// on its list for a moment. Off the main thread.
pub fn list(apps: &[App], on_screen: &[u32], held: &[u32]) -> (Vec<Window>, Vec<i32>) {
    let (mut windows, mut silent) = (Vec::new(), Vec::new());
    std::thread::scope(|scope| {
        let ask = |app| {
            scope.spawn(move || {
                waited_for();
                app_windows(app, on_screen, held)
            })
        };
        let asked: Vec<_> = apps.iter().map(|app| (app.pid, ask(app))).collect();
        for (pid, answer) in asked {
            match answer.join().ok().flatten() {
                Some(of) => windows.extend(of),
                None => silent.push(pid),
            }
        }
    });
    (windows, silent)
}

fn app_windows(app: &App, on_screen: &[u32], held: &[u32]) -> Option<Vec<Window>> {
    let mut out = Vec::new();
    let Some(el) = Element::app(app.pid) else { return Some(out) };
    for (nth, w) in el.windows()?.into_iter().enumerate() {
        let said = w.values(["AXRole", "AXSubrole", "AXTitle", "AXMinimized"]);
        if said.string(0).as_deref() != Some("AXWindow") {
            continue;
        }
        let subrole = said.string(1).unwrap_or_default();
        let title = said.string(2).unwrap_or_default();
        // Documents and their dialogs; not palettes, sheets or popovers.
        let kept = subrole == "AXStandardWindow" || (subrole == "AXDialog" && !title.is_empty());
        if !kept {
            continue;
        }
        let minimized = said.bool(3).unwrap_or(false);
        let id = w.window_id();
        // A window neither on screen nor put away is on another Space.
        let here = id.is_some_and(|n| on_screen.contains(&n) || held.contains(&n));
        if !(here || minimized || app.hidden) {
            continue;
        }
        let is = id.map_or(Is::Unnumbered(app.pid, nth), Is::Window);
        out.push(Window { is, pid: app.pid, id, title, app_name: app.name.clone(), bundle_id: app.bundle_id.clone(), minimized, app_hidden: app.hidden, alone: false, element: Some(w) });
    }
    Some(out)
}

/// The numbers of the ordinary windows on screen, front to back.
pub fn on_screen() -> Vec<u32> {
    type Ref = *mut std::ffi::c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> Ref;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(r: Ref);
    }
    const ON_SCREEN_ONLY: u32 = 1 << 0;
    const EXCLUDE_DESKTOP: u32 = 1 << 4;
    let list = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0) };
    if list.is_null() {
        return Vec::new();
    }
    let array = unsafe { &*(list as *const NSArray<NSDictionary<NSString, NSNumber>>) };
    let (number, layer) = (NSString::from_str("kCGWindowNumber"), NSString::from_str("kCGWindowLayer"));
    let mut out = Vec::new();
    for info in array.iter() {
        // Layer 0 holds documents; the menu bar, the Dock and panels like
        // ours sit above it.
        let on_layer_0 = info.objectForKey(&layer).is_some_and(|l| l.intValue() == 0);
        if let (true, Some(n)) = (on_layer_0, info.objectForKey(&number)) {
            out.push(n.unsignedIntValue());
        }
    }
    unsafe { CFRelease(list) };
    out
}

/// The app in front, by its process.
pub fn front() -> Option<i32> {
    NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier())
}

pub fn bundle_id(pid: i32) -> Option<String> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?.bundleIdentifier().map(|s| s.to_string())
}

/// The focused window's number in the app in front, and the app: what the switcher remembers as just used. An Accessibility question, so it is asked off the main thread: the app in front may be the one that hangs.
pub fn focused() -> Option<(u32, i32)> {
    let app = front()?;
    Some((Element::app(app)?.element("AXFocusedWindow")?.window_id()?, app))
}

/// The app's icon, as a PNG drawn at `px` pixels square.
pub fn icon_png(pid: i32, px: f64) -> Option<Vec<u8>> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    let icon = app.icon()?;
    png(&icon, px)
}

/// An installed app's icon by its bundle id, running or not.
pub fn bundle_icon_png(bundle_id: &str, px: f64) -> Option<Vec<u8>> {
    let workspace = NSWorkspace::sharedWorkspace();
    let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    let path = url.path()?;
    png(&workspace.iconForFile(&path), px)
}

/// An app to choose in Settings: its bundle id, its name, and its icon as a PNG.
pub struct Choice {
    pub id: String,
    pub name: String,
    pub icon: Option<Vec<u8>>,
}

/// The apps running, and those of `chosen` that are not, by their names, each with its icon `px` pixels square. An app may run twice, and one with no bundle cannot be told apart from another. Off the main thread: with every icon drawn it takes two frames, and five the first time.
pub fn choices(chosen: &[String], px: f64) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    for app in apps() {
        if !app.bundle_id.is_empty() && out.iter().all(|c| c.id != app.bundle_id) {
            out.push(Choice { icon: icon_png(app.pid, px), id: app.bundle_id, name: app.name });
        }
    }
    for id in chosen {
        if out.iter().all(|c| c.id != *id) {
            out.push(Choice { icon: bundle_icon_png(id, px), name: app_name(id), id: id.clone() });
        }
    }
    out.sort_by_key(|c| c.name.to_lowercase());
    out
}

/// The names `app_name` found, for as long as Settings are open: they are drawn at every frame, and each is two questions to the system.
static NAMES: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);

/// Settings are open anew: an app may have come, gone or been renamed.
pub fn forget_names() {
    *NAMES.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// An installed app's name by its bundle id, running or not, as the Finder
/// shows it; the id itself where the Mac has no such app now.
pub fn app_name(bundle_id: &str) -> String {
    if let Some(name) = NAMES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|n| n.get(bundle_id)) {
        return name.clone();
    }
    let name = look_name_up(bundle_id);
    NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(bundle_id.into(), name.clone());
    name
}

fn look_name_up(bundle_id: &str) -> String {
    let id = NSString::from_str(bundle_id);
    if let Some(name) = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).firstObject().and_then(|a| a.localizedName()) {
        return name.to_string();
    }
    let workspace = NSWorkspace::sharedWorkspace();
    let path = workspace.URLForApplicationWithBundleIdentifier(&id).and_then(|url| url.path());
    path.map(|p| objc2_foundation::NSFileManager::defaultManager().displayNameAtPath(&p).to_string().trim_end_matches(".app").to_string()).unwrap_or_else(|| bundle_id.to_string())
}

fn png(image: &objc2_app_kit::NSImage, px: f64) -> Option<Vec<u8>> {
    use objc2::AllocAnyThread as _;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext};
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize};

    let side = px as isize;
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(px, px));
    image.drawInRect_fromRect_operation_fraction(rect, NSRect::ZERO, NSCompositingOperation::SourceOver, 1.0);
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let data = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(data.to_vec())
}
