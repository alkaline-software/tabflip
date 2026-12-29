//! The Accessibility API and the few CoreFoundation calls around it,
//! declared by hand: the crates that wrap
//! them pull in far more than the dozen functions used here.
//!
//! CoreFoundation strings, arrays and dictionaries are the same objects as
//! Foundation's (toll-free bridged), so a value read here is looked at as
//! an `NSString` or `NSArray` rather than through CF's own getters.

use std::ffi::c_void;

use objc2_foundation::{NSArray, NSNumber, NSString};

pub type Ref = *mut c_void;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
    static kAXTrustedCheckOptionPrompt: Ref;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementCreateSystemWide() -> Ref;
    fn AXUIElementCopyAttributeValue(element: Ref, attribute: Ref, value: *mut Ref) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(element: Ref, attributes: Ref, options: u32, values: *mut Ref) -> i32;
    fn AXUIElementSetAttributeValue(element: Ref, attribute: Ref, value: Ref) -> i32;
    fn AXUIElementPerformAction(element: Ref, action: Ref) -> i32;
    fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
    fn _AXUIElementGetWindow(element: Ref, id: *mut u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRetain(r: Ref) -> Ref;
    fn CFRelease(r: Ref);
    fn CFDictionaryCreate(alloc: Ref, keys: *const Ref, values: *const Ref, n: isize, key_cb: Ref, value_cb: Ref) -> Ref;
    fn CFBooleanGetValue(b: Ref) -> bool;
    fn CFGetTypeID(r: Ref) -> usize;
    fn CFBooleanGetTypeID() -> usize;
    static kCFBooleanTrue: Ref;
    static kCFBooleanFalse: Ref;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}

/// Whether the app may read and move other apps' windows and watch the
/// keyboard: Accessibility, in System Settings.
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Whether the system now refuses to answer for want of Accessibility. The
/// flag above is what it was at launch, and a tap may go on saying it is on
/// after the grant is gone; a question refused is so now. The Dock is asked,
/// which is always there (the system-wide element answers the same with the
/// grant and without it), and nothing is asked of the person. Off the main
/// thread: with the grant there, it is another app that answers.
pub fn refused() -> bool {
    const API_DISABLED: i32 = -25211;
    let dock = objc2_app_kit::NSRunningApplication::runningApplicationsWithBundleIdentifier(&name("com.apple.dock"));
    let Some(dock) = dock.firstObject().and_then(|a| Element::app(a.processIdentifier())) else { return false };
    let mut out: Ref = std::ptr::null_mut();
    let err = unsafe { AXUIElementCopyAttributeValue(dock.0, as_ref(&name("AXRole")), &mut out) };
    if !out.is_null() {
        unsafe { CFRelease(out) };
    }
    err == API_DISABLED
}

/// The system's own question, which puts the app in Accessibility's list
/// and offers to open it there. A probe copy asks the person nothing.
pub fn ask_trust() -> bool {
    if super::switcher::lets_be() {
        return false;
    }
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(std::ptr::null_mut(), keys.as_ptr(), values.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks as *const c_void as Ref, &kCFTypeDictionaryValueCallBacks as *const c_void as Ref);
        let ok = AXIsProcessTrustedWithOptions(options);
        CFRelease(options);
        ok
    }
}

/// How long any question to any app may take, a quarter of a second, set
/// once for the process. A timeout set on an app's element covers that
/// element alone; its windows would wait the system's default of six
/// seconds on an app that hangs.
pub fn limit_waits() {
    unsafe {
        let all = AXUIElementCreateSystemWide();
        if !all.is_null() {
            AXUIElementSetMessagingTimeout(all, TIMEOUT);
            CFRelease(all);
        }
    }
}

const TIMEOUT: f32 = 0.25;

/// An owned reference to an Accessibility element: an app or one of its
/// windows. CF objects may be used from any thread.
pub struct Element(Ref);

unsafe impl Send for Element {}
unsafe impl Sync for Element {}

impl Clone for Element {
    fn clone(&self) -> Self {
        Element(unsafe { CFRetain(self.0) })
    }
}

impl Drop for Element {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

/// A value an attribute holds, released when dropped.
struct Value(Ref);

impl Drop for Value {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

/// What an element said to several questions asked as one (`Element::values`), by their places.
pub struct Said(Option<objc2::rc::Retained<NSArray>>);

impl Said {
    fn at(&self, i: usize) -> Option<objc2::rc::Retained<objc2::runtime::AnyObject>> {
        let all = self.0.as_ref()?;
        (i < all.count()).then(|| all.objectAtIndex(i))
    }

    pub fn string(&self, i: usize) -> Option<String> {
        self.at(i)?.downcast_ref::<NSString>().map(|s| s.to_string())
    }

    pub fn bool(&self, i: usize) -> Option<bool> {
        self.at(i)?.downcast_ref::<NSNumber>().map(|n| n.boolValue())
    }
}

fn name(text: &str) -> objc2::rc::Retained<NSString> {
    NSString::from_str(text)
}

fn as_ref(s: &NSString) -> Ref {
    s as *const NSString as Ref
}

impl Element {
    /// The app with this process id. Every question to it gives up after
    /// a quarter of a second, so an app that hangs cannot stall the
    /// switcher.
    pub fn app(pid: i32) -> Option<Element> {
        let r = unsafe { AXUIElementCreateApplication(pid) };
        if r.is_null() {
            return None;
        }
        unsafe { AXUIElementSetMessagingTimeout(r, TIMEOUT) };
        Some(Element(r))
    }

    fn copy(&self, attribute: &str) -> Option<Value> {
        let attr = name(attribute);
        let mut out: Ref = std::ptr::null_mut();
        let err = unsafe { AXUIElementCopyAttributeValue(self.0, as_ref(&attr), &mut out) };
        (err == 0 && !out.is_null()).then(|| Value(out))
    }

    /// Several attributes in one question. Each is a trip to the app and back, and a window has four to tell of: thirty windows were a hundred and twenty trips. One the app has no answer for is no string and no number here, as asked alone.
    pub fn values<const N: usize>(&self, attributes: [&str; N]) -> Said {
        let names = NSArray::from_retained_slice(&attributes.map(name));
        let mut out: Ref = std::ptr::null_mut();
        let err = unsafe { AXUIElementCopyMultipleAttributeValues(self.0, objc2::rc::Retained::as_ptr(&names) as Ref, 0, &mut out) };
        if err != 0 || out.is_null() {
            return Said(None);
        }
        // Copied, so owned here.
        Said(unsafe { objc2::rc::Retained::from_raw(out as *mut NSArray) })
    }

    pub fn bool(&self, attribute: &str) -> Option<bool> {
        let v = self.copy(attribute)?;
        unsafe {
            if CFGetTypeID(v.0) == CFBooleanGetTypeID() {
                return Some(CFBooleanGetValue(v.0));
            }
        }
        let obj = unsafe { &*(v.0 as *const objc2::runtime::AnyObject) };
        obj.downcast_ref::<NSNumber>().map(|n| n.boolValue())
    }

    pub fn element(&self, attribute: &str) -> Option<Element> {
        let v = self.copy(attribute)?;
        let r = v.0;
        std::mem::forget(v);
        Some(Element(r))
    }

    /// An app's windows, or None when it did not answer in time: one that
    /// has none says so.
    pub fn windows(&self) -> Option<Vec<Element>> {
        const CANNOT_COMPLETE: i32 = -25204;
        let mut out: Ref = std::ptr::null_mut();
        let err = unsafe { AXUIElementCopyAttributeValue(self.0, as_ref(&name("AXWindows")), &mut out) };
        if err == CANNOT_COMPLETE {
            return None;
        }
        if err != 0 || out.is_null() {
            return Some(Vec::new());
        }
        let v = Value(out);
        let obj = unsafe { &*(v.0 as *const objc2::runtime::AnyObject) };
        let Some(array) = obj.downcast_ref::<NSArray>() else { return Some(Vec::new()) };
        Some(array.iter().map(|item| Element(unsafe { CFRetain(objc2::rc::Retained::as_ptr(&item) as Ref) })).collect())
    }

    pub fn set_bool(&self, attribute: &str, value: bool) -> bool {
        let attr = name(attribute);
        let v = unsafe { if value { kCFBooleanTrue } else { kCFBooleanFalse } };
        unsafe { AXUIElementSetAttributeValue(self.0, as_ref(&attr), v) == 0 }
    }

    pub fn set_element(&self, attribute: &str, value: &Element) -> bool {
        let attr = name(attribute);
        unsafe { AXUIElementSetAttributeValue(self.0, as_ref(&attr), value.0) == 0 }
    }

    pub fn perform(&self, action: &str) -> bool {
        let action = name(action);
        unsafe { AXUIElementPerformAction(self.0, as_ref(&action)) == 0 }
    }

    /// The window server's number for a window: what `CGWindowList` and
    /// SkyLight know it by. A private call, but one every window manager
    /// on the Mac uses.
    pub fn window_id(&self) -> Option<u32> {
        let mut id = 0u32;
        let err = unsafe { _AXUIElementGetWindow(self.0, &mut id) };
        (err == 0 && id != 0).then_some(id)
    }
}

type Told = extern "C" fn(observer: Ref, element: Ref, notice: Ref, info: Ref);

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXObserverCreate(pid: i32, callback: Told, out: *mut Ref) -> i32;
    fn AXObserverAddNotification(observer: Ref, element: Ref, notice: Ref, info: Ref) -> i32;
    fn AXObserverGetRunLoopSource(observer: Ref) -> Ref;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRunLoopGetMain() -> Ref;
    fn CFRunLoopAddSource(rl: Ref, source: Ref, mode: Ref);
    fn CFRunLoopRemoveSource(rl: Ref, source: Ref, mode: Ref);
    static kCFRunLoopCommonModes: Ref;
}

/// A window or an app watched, for as long as this is held: what it says of
/// itself is told as it happens, so nothing asks.
pub struct Watch(Ref);

unsafe impl Send for Watch {}

impl Watch {
    /// One window: told of when it is closed, minimized or brought back, which the app says once it is so. A window's motion into the Dock takes a while.
    pub fn on(pid: i32, window: &Element, told: fn()) -> Option<Watch> {
        Self::of(pid, window, &["AXUIElementDestroyed", "AXWindowMiniaturized", "AXWindowDeminiaturized"], told)
    }

    /// An app: told of when another of its windows takes the keyboard.
    pub fn focus(pid: i32, told: fn()) -> Option<Watch> {
        Self::of(pid, &Element::app(pid)?, &["AXFocusedWindowChanged"], told)
    }

    /// Off the main thread, since the app is asked; `told` is called on it. None where the app hears of none of it: one that is still starting.
    fn of(pid: i32, element: &Element, notices: &[&str], told: fn()) -> Option<Watch> {
        extern "C" fn heard(_: Ref, _: Ref, _: Ref, info: Ref) {
            let told: fn() = unsafe { std::mem::transmute(info) };
            told();
        }
        let mut observer: Ref = std::ptr::null_mut();
        if unsafe { AXObserverCreate(pid, heard, &mut observer) } != 0 || observer.is_null() {
            return None;
        }
        let mut heard_of = false;
        for notice in notices {
            heard_of |= unsafe { AXObserverAddNotification(observer, element.0, as_ref(&name(notice)), told as *const () as Ref) } == 0;
        }
        if !heard_of {
            unsafe { CFRelease(observer) };
            return None;
        }
        unsafe { CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer), kCFRunLoopCommonModes) };
        Some(Watch(observer))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(self.0), kCFRunLoopCommonModes);
            CFRelease(self.0);
        }
    }
}
