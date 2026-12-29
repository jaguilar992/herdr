use std::ffi::{c_char, CStr};

use super::{cf_release, Boolean, CfStringRef, CfTypeRef};
use crate::terminal_theme::HostAppearance;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFPreferencesAnyApplication: CfStringRef;
    static kCFPreferencesCurrentUser: CfStringRef;
    static kCFPreferencesAnyHost: CfStringRef;

    fn CFPreferencesSynchronize(app: CfStringRef, user: CfStringRef, host: CfStringRef) -> Boolean;
    fn CFPreferencesCopyValue(
        key: CfStringRef,
        app: CfStringRef,
        user: CfStringRef,
        host: CfStringRef,
    ) -> CfTypeRef;
    fn CFGetTypeID(value: CfTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringCreateWithCString(
        allocator: CfTypeRef,
        string: *const c_char,
        encoding: u32,
    ) -> CfStringRef;
    fn CFStringGetCString(
        string: CfStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> Boolean;
}

pub(crate) fn read_system_appearance() -> Option<HostAppearance> {
    const UTF8: u32 = 0x0800_0100;
    let mut name = [0u8; 6];
    // SAFETY: The domain constants are framework-owned. Each Create/Copy result is
    // released once, and the value is checked before using it as a CFString.
    unsafe {
        let (app, user, host) = (
            kCFPreferencesAnyApplication,
            kCFPreferencesCurrentUser,
            kCFPreferencesAnyHost,
        );
        // Reload the global preference so a running client sees System Settings changes.
        if CFPreferencesSynchronize(app, user, host) == 0 {
            return None;
        }
        let key =
            CFStringCreateWithCString(std::ptr::null(), c"AppleInterfaceStyle".as_ptr(), UTF8);
        if key.is_null() {
            return None;
        }
        let value = CFPreferencesCopyValue(key, app, user, host);
        cf_release(key);
        if value.is_null() {
            return Some(HostAppearance::Light);
        }
        let valid = CFGetTypeID(value) == CFStringGetTypeID()
            && CFStringGetCString(value, name.as_mut_ptr().cast(), name.len() as isize, UTF8) != 0;
        cf_release(value);
        if !valid {
            return None;
        }
    }
    match CStr::from_bytes_until_nul(&name).ok()?.to_bytes() {
        b"Dark" => Some(HostAppearance::Dark),
        b"Light" => Some(HostAppearance::Light),
        _ => None,
    }
}
