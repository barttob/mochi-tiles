//! Telling screens apart for good.

use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
use windows::Win32::UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME;
use windows::core::HSTRING;

/// What the screen on output `name` (`\\.\DISPLAY1`) is known by, also after it was unplugged: its model, and where it is
/// plugged in. The outputs' names change places meanwhile. `name` itself when Windows does not say.
pub fn key(name: &str) -> String {
    let mut device = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let flags = EDD_GET_DEVICE_INTERFACE_NAME;
    let found = unsafe { EnumDisplayDevicesW(&HSTRING::from(name), 0, &mut device, flags) }.as_bool();
    let end = device.DeviceID.iter().position(|unit| *unit == 0).unwrap_or(device.DeviceID.len());
    if found && end > 0 { String::from_utf16_lossy(&device.DeviceID[..end]) } else { name.into() }
}
