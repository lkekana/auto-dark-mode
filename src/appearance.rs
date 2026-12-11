use crate::state::{ScheduleType, SharedState};
use log::{info, warn};
use objc2::runtime::Bool;
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication};
use objc2_foundation::{MainThreadMarker, NSArray};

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

#[link(name = "SkyLight", kind = "framework")]
unsafe extern "C" {
    pub fn SLSSetAppearanceThemeLegacy(dark: Bool);
    pub fn SLSGetAppearanceThemeLegacy() -> Bool;
    pub fn SLSGetAppearanceThemeSwitchesAutomatically() -> Bool;
    pub fn SLSSetAppearanceThemeSwitchesAutomatically(auto: Bool);
}

pub fn check_dark_mode_sys() -> bool {
    let is_dark = unsafe { SLSGetAppearanceThemeLegacy().as_bool() };
    info!("SLS Dark mode: is_dark={}", is_dark);
    is_dark
}

pub fn check_auto_dark_mode_sys() -> bool {
    let is_auto = unsafe { SLSGetAppearanceThemeSwitchesAutomatically().as_bool() };
    info!("SLS Auto Dark mode: is_auto={}", is_auto);
    is_auto
}

pub fn enable_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeLegacy(Bool::YES) };
}

pub fn disable_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeLegacy(Bool::NO) };
}

pub fn enable_auto_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeSwitchesAutomatically(Bool::YES) };
}

pub fn disable_auto_dark_mode_sys() {
    unsafe { SLSSetAppearanceThemeSwitchesAutomatically(Bool::NO) };
}

pub fn toggle_dark_light_mode(state: &SharedState) -> bool {
    let (current_dark_mode, system_auto_dark_mode) = {
        let s = state.borrow();
        (s.is_dark_mode, s.system_auto_dark_mode)
    };

    if system_auto_dark_mode {
        warn!("System auto dark mode is enabled, we will disable and override it");
    }

    if system_auto_dark_mode {
        crate::appearance::disable_auto_dark_mode_sys();

        // set schedule type to last used
        let last_used_schedule_type = state.borrow().last_used_schedule_type;
        state.borrow_mut().schedule_type = last_used_schedule_type;
    }

    if current_dark_mode {
        crate::appearance::disable_dark_mode_sys();
    } else {
        crate::appearance::enable_dark_mode_sys();
    }

    let new_dark_mode = !current_dark_mode;
    info!("Toggling dark mode to {}", new_dark_mode);
    state.borrow_mut().is_dark_mode = new_dark_mode;

    if let Some(mtm) = MainThreadMarker::new() {
        if let Some(status_item) = state.borrow().status_item.get() {
            if let Some(button) = status_item.button(mtm) {
                let image = crate::utils::get_status_bar_icon(new_dark_mode);
                button.setImage(Some(&image));
            }
        }
    }

    new_dark_mode
}
