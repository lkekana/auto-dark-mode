use objc2_app_kit::{NSApplication, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
use objc2_foundation::{MainThreadMarker, NSArray};

pub fn check_dark_mode_obj2(mtm: MainThreadMarker) -> bool {
    // Get the shared NSApplication and its effective appearance
    let app = NSApplication::sharedApplication(mtm);
    let appearance = app.effectiveAppearance();

    // Check if the appearance best matches Dark Aqua or Light Aqua
    unsafe {
        let names = NSArray::from_slice(&[
            NSAppearanceNameAqua,
            NSAppearanceNameDarkAqua,
        ]);

        if let Some(best_match) = appearance.bestMatchFromAppearancesWithNames(&names) {
            println!("Best match appearance: {:?}", best_match);
            return &*best_match == NSAppearanceNameDarkAqua;
        }
    }

    false
}

#[link(name = "SkyLight", kind = "framework")]
unsafe extern "C" {
    pub fn SLSSetAppearanceThemeLegacy(dark: objc2::runtime::Bool);
    pub fn SLSGetAppearanceThemeLegacy() -> objc2::runtime::Bool;
}

pub fn check_dark_mode_sys(mtm: MainThreadMarker) -> bool {
    let is_dark = unsafe { SLSGetAppearanceThemeLegacy().as_bool() };
    println!("SLS Dark mode: is_dark={}", is_dark);
    is_dark
}

pub fn enable_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeLegacy(objc2::runtime::Bool::YES) };
}

pub fn disable_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeLegacy(objc2::runtime::Bool::NO) };
}