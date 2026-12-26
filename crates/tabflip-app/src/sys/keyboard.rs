//! Where the letters are on the keyboard in use. A key code is a place, and
//! what is typed there is the layout's to say.

use std::ffi::c_void;

use tabflip_core::keys::Letters;

type Ref = *mut c_void;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Ref;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> Ref;
    fn TISGetInputSourceProperty(source: Ref, key: Ref) -> Ref;
    static kTISPropertyUnicodeKeyLayoutData: Ref;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(layout: *const c_void, code: u16, action: u16, modifiers: u32, kind: u32, options: u32, dead: *mut u32, most: usize, len: *mut usize, out: *mut u16) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataGetBytePtr(data: Ref) -> *const u8;
    fn CFRelease(r: Ref);
}

/// The letters the list answers, by the keyboard in use: what each key types
/// with ⌘ held, as a menu's shortcuts go. A keyboard of another script that
/// types none of them goes by the Latin one beside it. On the main thread,
/// where the system wants to be asked.
pub fn letters() -> Letters {
    let own = of(unsafe { TISCopyCurrentKeyboardLayoutInputSource() });
    let mut at = own.unwrap_or(Letters([Letters::NOWHERE; 4]));
    if at.0.contains(&Letters::NOWHERE) {
        let latin = of(unsafe { TISCopyCurrentASCIICapableKeyboardLayoutInputSource() }).unwrap_or_default();
        for (code, theirs) in at.0.iter_mut().zip(latin.0) {
            if *code == Letters::NOWHERE {
                *code = theirs;
            }
        }
    }
    at
}

/// The letters of one input source, let go of after.
fn of(source: Ref) -> Option<Letters> {
    if source.is_null() {
        return None;
    }
    let data = unsafe { TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) };
    let found = (!data.is_null()).then(|| {
        let layout = unsafe { CFDataGetBytePtr(data) } as *const c_void;
        Letters::found(|code| typed(layout, code))
    });
    unsafe { CFRelease(source) };
    found
}

fn typed(layout: *const c_void, code: u16) -> Option<char> {
    const DISPLAY: u16 = 3;
    const CMD: u32 = 1;
    const NO_DEAD_KEYS: u32 = 1;
    let (mut dead, mut len, mut out) = (0u32, 0usize, [0u16; 4]);
    let err = unsafe { UCKeyTranslate(layout, code, DISPLAY, CMD, LMGetKbdType() as u32, NO_DEAD_KEYS, &mut dead, out.len(), &mut len, out.as_mut_ptr()) };
    if err != 0 || len != 1 {
        return None;
    }
    char::from_u32(out[0] as u32)
}
