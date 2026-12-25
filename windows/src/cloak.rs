//! Cloaking other programs' windows: out of sight at once, while they stay visible to their programs.
//!
//! Windows documents this for a program's own windows only. For others Explorer does it, as it does for the windows of
//! other virtual desktops, through an interface that is not documented (docs/decisions/0004-hiding.md).

use core::ffi::c_void;

use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IServiceProvider,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// `CLSID_ImmersiveShell`: Explorer's own services.
const IMMERSIVE_SHELL: GUID = GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239);
/// The kind of cloak (`AVCT_DEFAULT`), apart from the one virtual desktops use, and its two values.
const KIND: u32 = 1;
const ON: i32 = 2;
const OFF: i32 = 0;

// `#[interface]` makes every method public to its module's parent; the methods never called only keep their places
// in the table, with opaque types. Windows gives an interface a new id when its methods change, so an unknown one is
// refused rather than called wrongly.
#[allow(non_snake_case, dead_code)]
mod internal {
    use core::ffi::c_void;

    use windows::core::HRESULT;
    use windows_core::{IUnknown, IUnknown_Vtbl, interface};

    #[interface("1841c6d7-4f9d-42c0-af41-8747538f10e5")]
    pub(super) unsafe trait IApplicationViewCollection: IUnknown {
        fn GetViews(&self, views: *mut *mut c_void) -> HRESULT;
        fn GetViewsByZOrder(&self, views: *mut *mut c_void) -> HRESULT;
        fn GetViewsByAppUserModelId(&self, id: *const u16, views: *mut *mut c_void) -> HRESULT;
        pub(super) fn GetViewForHwnd(&self, window: *mut c_void, view: *mut *mut c_void) -> HRESULT;
    }

    #[interface("372e1d3b-38d3-42e4-a15b-8ab2b178f513")]
    pub(super) unsafe trait IApplicationView: IUnknown {
        // IInspectable's.
        fn GetIids(&self, count: *mut u32, ids: *mut *mut c_void) -> HRESULT;
        fn GetRuntimeClassName(&self, name: *mut *mut c_void) -> HRESULT;
        fn GetTrustLevel(&self, level: *mut i32) -> HRESULT;
        // Its own.
        fn SetFocus(&self) -> HRESULT;
        fn SwitchTo(&self) -> HRESULT;
        fn TryInvokeBack(&self, callback: *mut c_void) -> HRESULT;
        fn GetThumbnailWindow(&self, window: *mut *mut c_void) -> HRESULT;
        fn GetMonitor(&self, monitor: *mut *mut c_void) -> HRESULT;
        fn GetVisibility(&self, visibility: *mut i32) -> HRESULT;
        pub(super) fn SetCloak(&self, kind: u32, value: i32) -> HRESULT;
    }
}

/// COM on this thread while it lives. A thread that is in another apartment already keeps it, which serves as well.
struct Com(bool);

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Cloaks windows through Explorer, and waits for it to answer: not for a thread that must not wait. Belongs to its
/// thread.
pub struct Cloaker {
    /// None until used, and after Explorer went away.
    views: Option<internal::IApplicationViewCollection>,
    /// Declared last: dropped after the interface.
    _com: Com,
}

impl Cloaker {
    pub fn new() -> Self {
        let com = Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());
        Self { views: None, _com: com }
    }

    /// Cloaks the window or takes the cloak off. Fails without Explorer, for windows it does not count as a program's,
    /// and on a Windows whose interface is another one.
    pub fn set(&mut self, id: WindowId, cloaked: bool) -> crate::Result<()> {
        if let Some(views) = &self.views
            && set(views, id, cloaked).is_ok()
        {
            return Ok(());
        }
        // Explorer may have restarted since.
        let shell: IServiceProvider = unsafe { CoCreateInstance(&IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER) }?;
        let views = unsafe { shell.QueryService(&internal::IApplicationViewCollection::IID) }?;
        set(self.views.insert(views), id, cloaked)
    }
}

impl Default for Cloaker {
    fn default() -> Self {
        Self::new()
    }
}

fn set(views: &internal::IApplicationViewCollection, id: WindowId, cloaked: bool) -> crate::Result<()> {
    let view = owned(|out| unsafe { views.GetViewForHwnd(id.raw() as *mut c_void, out) })?;
    let view: internal::IApplicationView = view.cast()?;
    unsafe { view.SetCloak(KIND, if cloaked { ON } else { OFF }) }.ok()
}

/// The object a call hands out through its last parameter.
fn owned(call: impl FnOnce(*mut *mut c_void) -> HRESULT) -> crate::Result<IUnknown> {
    let mut raw: *mut c_void = core::ptr::null_mut();
    call(&mut raw).ok()?;
    if raw.is_null() {
        return Err(crate::Error::new(E_FAIL, "nothing found"));
    }
    // SAFETY: the call succeeded, so `raw` is a COM object this function now owns one reference of.
    Ok(unsafe { IUnknown::from_raw(raw) })
}
