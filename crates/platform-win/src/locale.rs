// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! User preferences for an unpackaged desktop app; no package identity required.

#[cfg(windows)]
pub fn preferred_languages() -> Vec<String> {
    use windows::System::UserProfile::GlobalizationPreferences;
    if let Ok(languages) = GlobalizationPreferences::Languages() {
        if let Ok(size) = languages.Size() {
            let result: Vec<String> = (0..size)
                .filter_map(|i| languages.GetAt(i).ok().map(|s| s.to_string_lossy()))
                .collect();
            if !result.is_empty() {
                return result;
            }
        }
    }
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    // Settings can change between the size and fill calls. Retry with a newly
    // sized buffer; never treat a partial MULTI_SZ as the user's complete list.
    for _ in 0..3 {
        let mut count = 0;
        let mut length = 0;
        unsafe {
            if GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                windows::core::PWSTR::null(),
                &mut length,
            )
            .is_err()
            {
                break;
            }
            let mut buffer = vec![0u16; length as usize];
            if GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                windows::core::PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
            .is_ok()
            {
                return buffer
                    .split(|c| *c == 0)
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| String::from_utf16(s).ok())
                    .collect();
            }
        }
    }
    Vec::new()
}

#[cfg(not(windows))]
pub fn preferred_languages() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
pub fn format_locale() -> String {
    use windows::Win32::Globalization::{GetUserDefaultLocaleName, MAX_LOCALE_NAME};
    let mut buffer = [0u16; MAX_LOCALE_NAME as usize];
    let size = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    if size > 1 {
        String::from_utf16_lossy(&buffer[..size as usize - 1])
    } else {
        observer_model::i18n::locale().to_string()
    }
}

#[cfg(not(windows))]
pub fn format_locale() -> String {
    observer_model::i18n::locale().to_string()
}

#[cfg(windows)]
fn initialize_webview_apartment() -> windows_core::Result<()> {
    use std::cell::RefCell;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // The guard stays on the creating thread until it exits.
            unsafe { CoUninitialize() };
        }
    }
    thread_local! {
        static APARTMENT: RefCell<Option<Apartment>> = const { RefCell::new(None) };
    }
    APARTMENT.with(|apartment| {
        let mut apartment = apartment.borrow_mut();
        if apartment.is_none() {
            // This factory precedes Wry's own STA initialization. Being on the
            // UI thread alone does not initialize COM for WebView2.
            windows_core::HRESULT(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.0)
                .ok()?;
            *apartment = Some(Apartment);
        }
        Ok(())
    })
}

#[cfg(windows)]
pub fn webview_environment(
    data_directory: &std::path::Path,
    arguments: &str,
) -> windows_core::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2EnvironmentOptions,
        COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY,
    };
    use webview2_com::{
        CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler,
    };
    use windows_core::{Error, HRESULT, HSTRING, PCWSTR};
    initialize_webview_apartment()?;
    let options = CoreWebView2EnvironmentOptions::default();
    let (sender, receiver) = std::sync::mpsc::channel();
    // These options mirror Wry's factory. The language is the negotiated catalog
    // locale; browser extensions remain disabled and existing flags are retained.
    unsafe {
        options.set_additional_browser_arguments(arguments.to_string());
        options.set_are_browser_extensions_enabled(false);
        options.set_language(observer_model::i18n::locale().to_string());
        options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data_directory.as_os_str()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
                move |result, environment| {
                    let result = result.and_then(|_| {
                        environment
                            .ok_or_else(|| Error::from_hresult(HRESULT(0x80004003_u32 as i32)))
                    });
                    sender
                        .send(result)
                        .map_err(|_| Error::from_hresult(HRESULT(0x8000FFFF_u32 as i32)))
                },
            )),
        )?;
    }
    // Must run on Tauri's UI STA: pump COM callbacks while creation completes.
    webview2_com::wait_with_pump(receiver)
        .map_err(|_| Error::from_hresult(HRESULT(0x80004005_u32 as i32)))?
}

/// Wrap the shared WebView2 environment so controllers built from it always use
/// the named persistent profile (`profile_name`) inside the single shared user
/// data folder and browser process. Fails closed on `"Default"`, empty names,
/// runtimes lacking `ICoreWebView2Environment10`, or non-options controller calls.
#[cfg(windows)]
pub fn webview_environment_with_profile(
    data_directory: &std::path::Path,
    arguments: &str,
    profile_name: &str,
) -> windows_core::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment, ICoreWebView2Environment10,
    };
    use windows_core::{Error, Interface, HRESULT, HSTRING};

    if profile_name.is_empty() || profile_name.eq_ignore_ascii_case("Default") {
        return Err(Error::from_hresult(HRESULT(0x80070057_u32 as i32)));
    }
    let base = webview_environment(data_directory, arguments)?;
    let inner: ICoreWebView2Environment10 = base.cast()?;
    let wrapped: ICoreWebView2Environment10 = ProfiledWebView2Environment {
        inner,
        profile_name: HSTRING::from(profile_name),
    }
    .into();
    wrapped.cast::<ICoreWebView2Environment>()
}

/// Verify that `controller` is attached to the expected persistent named profile
/// (never `"Default"`, never in-private) and return its on-disk `ProfilePath`.
#[cfg(windows)]
pub fn verify_webview_profile(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    expected_profile_name: &str,
) -> Option<std::path::PathBuf> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_13;
    use windows_core::{Interface, BOOL, PWSTR};

    if expected_profile_name.is_empty() || expected_profile_name.eq_ignore_ascii_case("Default") {
        return None;
    }
    let webview = unsafe { controller.CoreWebView2().ok()? };
    let webview13: ICoreWebView2_13 = webview.cast().ok()?;
    let profile = unsafe { webview13.Profile().ok()? };

    let mut raw_name = PWSTR::null();
    unsafe { profile.ProfileName(&mut raw_name).ok()? };
    let actual_name = webview2_com::take_pwstr(raw_name);
    if actual_name.eq_ignore_ascii_case("Default")
        || !actual_name.eq_ignore_ascii_case(expected_profile_name)
    {
        return None;
    }

    let mut in_private = BOOL::from(true);
    unsafe { profile.IsInPrivateModeEnabled(&mut in_private).ok()? };
    if in_private.as_bool() {
        return None;
    }

    let mut raw_path = PWSTR::null();
    unsafe { profile.ProfilePath(&mut raw_path).ok()? };
    let path = webview2_com::take_pwstr(raw_path);
    (!path.is_empty()).then(|| std::path::PathBuf::from(path))
}

/// Mark a retired named WebView2 profile for deletion via `ICoreWebView2Profile8::Delete`.
///
/// Must be called on the UI STA thread *after* `window.with_webview` has returned
/// (pass an extracted controller clone) because `Delete()` closes WebViews on that
/// profile synchronously. Refuses `"Default"` or any mismatched profile name.
#[cfg(windows)]
pub fn delete_webview_profile(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    expected_profile_name: &str,
) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile8, ICoreWebView2_13};
    use windows_core::Interface;

    if verify_webview_profile(controller, expected_profile_name).is_none() {
        return false;
    }
    let Ok(webview) = (unsafe { controller.CoreWebView2() }) else {
        return false;
    };
    let Ok(webview13) = webview.cast::<ICoreWebView2_13>() else {
        return false;
    };
    let Ok(profile) = (unsafe { webview13.Profile() }) else {
        return false;
    };
    let Ok(profile8) = profile.cast::<ICoreWebView2Profile8>() else {
        return false;
    };
    unsafe { profile8.Delete().is_ok() }
}

#[cfg(windows)]
#[allow(non_snake_case)]
#[windows_core::implement(
    webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment10
)]
struct ProfiledWebView2Environment {
    inner: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment10,
    profile_name: windows_core::HSTRING,
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreateCoreWebView2Controller(
        &self,
        _parentwindow: windows_webview::Win32::Foundation::HWND,
        _handler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
        >,
    ) -> windows_core::Result<()> {
        // Fail closed: never allow a non-options call to fall back to the Default profile.
        Err(windows_core::Error::from_hresult(windows_core::HRESULT(
            0x80004001_u32 as i32,
        )))
    }

    fn CreateWebResourceResponse(
        &self,
        content: windows_core::Ref<'_, windows_webview::Win32::System::Com::IStream>,
        statuscode: i32,
        reasonphrase: &windows_core::PCWSTR,
        headers: &windows_core::PCWSTR,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebResourceResponse,
    > {
        unsafe {
            self.inner.CreateWebResourceResponse(
                content.as_ref(),
                statuscode,
                *reasonphrase,
                *headers,
            )
        }
    }

    fn BrowserVersionString(
        &self,
        versioninfo: *mut windows_core::PWSTR,
    ) -> windows_core::Result<()> {
        unsafe { self.inner.BrowserVersionString(versioninfo) }
    }

    fn add_NewBrowserVersionAvailable(
        &self,
        eventhandler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2NewBrowserVersionAvailableEventHandler,
        >,
        token: *mut i64,
    ) -> windows_core::Result<()> {
        unsafe {
            self.inner
                .add_NewBrowserVersionAvailable(eventhandler.as_ref(), token)
        }
    }

    fn remove_NewBrowserVersionAvailable(&self, token: i64) -> windows_core::Result<()> {
        unsafe { self.inner.remove_NewBrowserVersionAvailable(token) }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment2_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreateWebResourceRequest(
        &self,
        uri: &windows_core::PCWSTR,
        method: &windows_core::PCWSTR,
        postdata: windows_core::Ref<'_, windows_webview::Win32::System::Com::IStream>,
        headers: &windows_core::PCWSTR,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2WebResourceRequest,
    > {
        unsafe {
            self.inner
                .CreateWebResourceRequest(*uri, *method, postdata.as_ref(), *headers)
        }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment3_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreateCoreWebView2CompositionController(
        &self,
        _parentwindow: windows_webview::Win32::Foundation::HWND,
        _handler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler,
        >,
    ) -> windows_core::Result<()> {
        Err(windows_core::Error::from_hresult(windows_core::HRESULT(
            0x80004001_u32 as i32,
        )))
    }

    fn CreateCoreWebView2PointerInfo(
        &self,
    ) -> windows_core::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PointerInfo>
    {
        unsafe { self.inner.CreateCoreWebView2PointerInfo() }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment4_Impl
    for ProfiledWebView2Environment_Impl
{
    fn GetAutomationProviderForWindow(
        &self,
        hwnd: windows_webview::Win32::Foundation::HWND,
    ) -> windows_core::Result<windows_core::IUnknown> {
        unsafe { self.inner.GetAutomationProviderForWindow(hwnd) }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment5_Impl
    for ProfiledWebView2Environment_Impl
{
    fn add_BrowserProcessExited(
        &self,
        eventhandler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2BrowserProcessExitedEventHandler,
        >,
        token: *mut i64,
    ) -> windows_core::Result<()> {
        unsafe {
            self.inner
                .add_BrowserProcessExited(eventhandler.as_ref(), token)
        }
    }

    fn remove_BrowserProcessExited(&self, token: i64) -> windows_core::Result<()> {
        unsafe { self.inner.remove_BrowserProcessExited(token) }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment6_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreatePrintSettings(
        &self,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PrintSettings,
    > {
        unsafe { self.inner.CreatePrintSettings() }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment7_Impl
    for ProfiledWebView2Environment_Impl
{
    fn UserDataFolder(&self, value: *mut windows_core::PWSTR) -> windows_core::Result<()> {
        unsafe { self.inner.UserDataFolder(value) }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment8_Impl
    for ProfiledWebView2Environment_Impl
{
    fn add_ProcessInfosChanged(
        &self,
        eventhandler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ProcessInfosChangedEventHandler,
        >,
        token: *mut i64,
    ) -> windows_core::Result<()> {
        unsafe {
            self.inner
                .add_ProcessInfosChanged(eventhandler.as_ref(), token)
        }
    }

    fn remove_ProcessInfosChanged(&self, token: i64) -> windows_core::Result<()> {
        unsafe { self.inner.remove_ProcessInfosChanged(token) }
    }

    fn GetProcessInfos(
        &self,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ProcessInfoCollection,
    > {
        unsafe { self.inner.GetProcessInfos() }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment9_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreateContextMenuItem(
        &self,
        label: &windows_core::PCWSTR,
        iconstream: windows_core::Ref<'_, windows_webview::Win32::System::Com::IStream>,
        kind: webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ContextMenuItem,
    > {
        unsafe {
            self.inner
                .CreateContextMenuItem(*label, iconstream.as_ref(), kind)
        }
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
impl webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment10_Impl
    for ProfiledWebView2Environment_Impl
{
    fn CreateCoreWebView2ControllerOptions(
        &self,
    ) -> windows_core::Result<
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ControllerOptions,
    > {
        unsafe {
            let options = self.inner.CreateCoreWebView2ControllerOptions()?;
            options.SetProfileName(&self.profile_name)?;
            options.SetIsInPrivateModeEnabled(false)?;
            Ok(options)
        }
    }

    fn CreateCoreWebView2ControllerWithOptions(
        &self,
        parentwindow: windows_webview::Win32::Foundation::HWND,
        options: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ControllerOptions,
        >,
        handler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
        >,
    ) -> windows_core::Result<()> {
        let Some(opts) = options.as_ref() else {
            return Err(windows_core::Error::from_hresult(windows_core::HRESULT(
                0x80070057_u32 as i32,
            )));
        };
        unsafe {
            opts.SetProfileName(&self.profile_name)?;
            opts.SetIsInPrivateModeEnabled(false)?;
            self.inner
                .CreateCoreWebView2ControllerWithOptions(parentwindow, opts, handler.as_ref())
        }
    }

    fn CreateCoreWebView2CompositionControllerWithOptions(
        &self,
        parentwindow: windows_webview::Win32::Foundation::HWND,
        options: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ControllerOptions,
        >,
        handler: windows_core::Ref<
            '_,
            webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler,
        >,
    ) -> windows_core::Result<()> {
        let Some(opts) = options.as_ref() else {
            return Err(windows_core::Error::from_hresult(windows_core::HRESULT(
                0x80070057_u32 as i32,
            )));
        };
        unsafe {
            opts.SetProfileName(&self.profile_name)?;
            opts.SetIsInPrivateModeEnabled(false)?;
            self.inner
                .CreateCoreWebView2CompositionControllerWithOptions(
                    parentwindow,
                    opts,
                    handler.as_ref(),
                )
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn webview_environment_with_profile_rejects_empty_and_default() {
        let dir = tempfile::tempdir().expect("tempdir");
        for bad in ["", "Default", "default", "DEFAULT"] {
            let err = webview_environment_with_profile(dir.path(), "", bad)
                .expect_err("must reject invalid profile name");
            assert_eq!(err.code(), windows_core::HRESULT(0x80070057_u32 as i32));
        }
    }

    #[test]
    #[ignore = "requires an interactive Windows session with WebView2 Runtime"]
    fn webview_environment_with_profile_creates_verifies_and_deletes_live_profile() {
        use webview2_com::CreateCoreWebView2ControllerCompletedHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2Environment10, ICoreWebView2Environment9,
        };
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        };
        use windows_core::{Interface, BOOL, HRESULT, PWSTR};

        let udf = tempfile::tempdir().expect("temp udf");
        let profile = "journal-0123456789abcdef0123456789abcdef";
        let env = webview_environment_with_profile(udf.path(), "", profile)
            .expect("create profiled webview environment");

        // Verify QueryInterface across the interfaces wry/tauri request.
        let _env9: ICoreWebView2Environment9 = env.cast().expect("QI Environment9");
        let env10: ICoreWebView2Environment10 = env.cast().expect("QI Environment10");

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("webview-profile-test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                320,
                240,
                None,
                None,
                None,
                None,
            )
            .expect("host window")
        };
        let raw_hwnd = windows_webview::Win32::Foundation::HWND(hwnd.0);

        // Non-options CreateCoreWebView2Controller must fail closed with E_NOTIMPL.
        let noop_handler =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|_res, _ctrl| Ok(())));
        let non_options = unsafe { env.CreateCoreWebView2Controller(raw_hwnd, &noop_handler) };
        assert_eq!(
            non_options
                .expect_err("non-options call must fail closed")
                .code(),
            HRESULT(0x80004001_u32 as i32)
        );

        let options = unsafe {
            env10
                .CreateCoreWebView2ControllerOptions()
                .expect("controller options")
        };
        let mut raw_opt_name = PWSTR::null();
        unsafe {
            options
                .ProfileName(&mut raw_opt_name)
                .expect("read option profile name");
        }
        assert_eq!(webview2_com::take_pwstr(raw_opt_name), profile);
        let mut opt_private = BOOL::from(true);
        unsafe {
            options
                .IsInPrivateModeEnabled(&mut opt_private)
                .expect("read option private flag");
        }
        assert!(!opt_private.as_bool());

        let (tx, rx) = std::sync::mpsc::channel();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |result, controller| {
                let outcome = result.and_then(|_| {
                    controller.ok_or_else(|| {
                        windows_core::Error::from_hresult(HRESULT(0x80004003_u32 as i32))
                    })
                });
                let _ = tx.send(outcome);
                Ok(())
            },
        ));
        unsafe {
            env10
                .CreateCoreWebView2ControllerWithOptions(raw_hwnd, &options, &handler)
                .expect("start controller creation");
        }
        let controller = webview2_com::wait_with_pump(rx)
            .expect("pump controller completion")
            .expect("controller created");

        assert!(verify_webview_profile(&controller, "Default").is_none());
        assert!(
            verify_webview_profile(&controller, "journal-ffffffffffffffffffffffffffffffff")
                .is_none()
        );
        let path =
            verify_webview_profile(&controller, profile).expect("verified matching named profile");
        println!("LIVE_PROFILE_PATH={}", path.display());
        assert!(
            path.starts_with(udf.path()),
            "expected {} under {}",
            path.display(),
            udf.path().display()
        );
        let expected_dir = format!("WV2Profile_{profile}");
        assert!(
            matches!(
                path.file_name().and_then(|n| n.to_str()),
                Some(name) if name == expected_dir || name == profile
            ),
            "unexpected profile folder name: {}",
            path.display()
        );
        assert!(!delete_webview_profile(&controller, "Default"));
        assert!(delete_webview_profile(&controller, profile));
        let _ = unsafe { controller.Close() };
        let _ = unsafe { DestroyWindow(hwnd) };
    }
}
