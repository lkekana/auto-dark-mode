// from appearance.rs
pub fn check_dark_mode_obj2(mtm: MainThreadMarker) -> bool {
    // Get the shared NSApplication and its effective appearance
    let app = NSApplication::sharedApplication(mtm);
    let appearance = app.effectiveAppearance();

    // Check if the appearance best matches Dark Aqua or Light Aqua
    unsafe {
        let names = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);

        if let Some(best_match) = appearance.bestMatchFromAppearancesWithNames(&names) {
            info!("Best match appearance: {:?}", best_match);
            return &*best_match == NSAppearanceNameDarkAqua;
        }
    }

    false
}

// from brightness.rs
pub fn enable_auto_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeSwitchesAutomatically(Bool::YES) };
}

// from errors.rs
use block2::RcBlock;
use objc2_app_kit::{NSAlert, NSAlertStyle, NSModalResponse, NSWindow};
use objc2_foundation::{MainThreadMarker, NSString, ns_string};

pub fn show_error_alert_async(
    window: &NSWindow,
    title: &str,
    details: &str,
    on_dismiss: impl Fn(NSModalResponse) + 'static,
) {
    let mtm = MainThreadMarker::new().expect("must be called from the main thread");

    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Critical);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(details));
    alert.addButtonWithTitle(ns_string!("OK"));

    let handler = RcBlock::new(move |response: NSModalResponse| {
        on_dismiss(response);
    });

    alert.beginSheetModalForWindow_completionHandler(window, Some(&handler));
}