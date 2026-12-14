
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