use crate::appearance::{check_auto_dark_mode_sys, check_dark_mode_sys};
use crate::brightness::{BrightnessSchedule, BrightnessSystemClient, get_brightness_schedule};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSMenuItem;
use objc2_core_location::CLLocationManager;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub struct AppState {
    pub brightness_client: Retained<BrightnessSystemClient>,
    pub latest_brightness_schedule: Option<BrightnessSchedule>,
    pub recent_latitude: Option<f64>,
    pub recent_longitude: Option<f64>,
    pub is_dark_mode: bool,
    pub is_auto_dark_mode: bool,
    pub is_daytime: bool,
    pub location_manager: Retained<CLLocationManager>,
}

pub type SharedState = Rc<RefCell<AppState>>;

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("brightness_client", &"<non-debug>") // Placeholder for non-debug field
            .field(
                "latest_brightness_schedule",
                &self.latest_brightness_schedule,
            )
            .field("recent_latitude", &self.recent_latitude)
            .field("recent_longitude", &self.recent_longitude)
            .field("is_dark_mode", &self.is_dark_mode)
            .field("is_auto_dark_mode", &self.is_auto_dark_mode)
            .field("is_daytime", &self.is_daytime)
            .field(
                "location_manager",
                &"<non-debug>", // Placeholder for non-debug field
            )
            .finish()
    }
}

impl Default for AppState {
    fn default() -> Self {
        let client = BrightnessSystemClient::init(BrightnessSystemClient::alloc());
        let schedule = get_brightness_schedule(&client);
        let manager = unsafe { CLLocationManager::new() };
        let is_daytime = schedule
            .as_ref()
            .and_then(|s| s.is_system_daytime)
            .unwrap_or(false);
        Self {
            brightness_client: client,
            latest_brightness_schedule: schedule,
            recent_latitude: None,
            recent_longitude: None,
            is_dark_mode: check_dark_mode_sys(),
            is_auto_dark_mode: check_auto_dark_mode_sys(),
            is_daytime: is_daytime,
            location_manager: manager,
        }
    }
}

impl AppState {
    pub fn new() -> SharedState {
        println!("Initializing AppState...");
        let client = BrightnessSystemClient::init(BrightnessSystemClient::alloc());
        let schedule = get_brightness_schedule(&client);
        let manager = unsafe { CLLocationManager::new() };
        let is_daytime = schedule
            .as_ref()
            .and_then(|s| s.is_system_daytime)
            .unwrap_or(false);
        Rc::new(RefCell::new(Self {
            brightness_client: client,
            latest_brightness_schedule: schedule,
            recent_latitude: None,
            recent_longitude: None,
            is_dark_mode: check_dark_mode_sys(),
            is_auto_dark_mode: check_auto_dark_mode_sys(),
            is_daytime: is_daytime,
            location_manager: manager,
        }))
    }
}
