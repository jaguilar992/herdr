use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
};

use crate::terminal_theme::HostAppearance;

pub(crate) fn read_system_appearance() -> Option<HostAppearance> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: Both strings are NUL-terminated literals, and the output buffer is a
    // DWORD whose size is passed in `size`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then_some(if value == 0 {
        HostAppearance::Dark
    } else {
        HostAppearance::Light
    })
}
