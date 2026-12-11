use crate::appearance::{check_auto_dark_mode_sys, check_dark_mode_sys};
use crate::brightness::{
    BrightnessSchedule, BrightnessSystemClient, get_brightness_schedule, is_daytime,
};
use crate::config::CustomSchedule;
use crate::night_shift::{NightShiftInfo, get_night_shift_info};
use crate::scheduler::{PollTarget, TimerTarget};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSDatePicker, NSMenu, NSPopUpButton, NSStatusItem};
use objc2_core_location::CLLocationManager;
use objc2_foundation::NSTimer;
use std::cell::{OnceCell, RefCell};
use std::fmt;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleType {
    SunsetSunrise = 0, // default
    NightShiftSync = 1,
    CustomSchedule = 2,
    Disabled = 3,
}

impl fmt::Display for ScheduleType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let schedule_str = match self {
            ScheduleType::SunsetSunrise => "Sunset/Sunrise",
            ScheduleType::NightShiftSync => "Night Shift Sync",
            ScheduleType::CustomSchedule => "Custom Schedule",
            ScheduleType::Disabled => "Disabled",
        };
        write!(f, "{}", schedule_str)
    }
}

#[derive(Clone)]
pub struct AppState {
    pub system_auto_dark_mode: bool,
    pub status_item: OnceCell<Retained<NSStatusItem>>,
    pub schedule_submenu: OnceCell<Retained<NSMenu>>,
    pub popup: OnceCell<Retained<NSPopUpButton>>,
    pub start_picker: OnceCell<Retained<NSDatePicker>>,
    pub end_picker: OnceCell<Retained<NSDatePicker>>,
    pub schedule_type: ScheduleType,
    pub custom_schedule: Option<CustomSchedule>,
    pub brightness_client: Retained<BrightnessSystemClient>,
    pub latest_brightness_schedule: Option<BrightnessSchedule>,
    pub night_shift_info: Option<NightShiftInfo>,
    pub recent_latitude: Option<f64>,
    pub recent_longitude: Option<f64>,
    pub is_dark_mode: bool,
    pub is_daytime: bool,
    pub location_manager: Retained<CLLocationManager>,
    pub location_delegate: OnceCell<Retained<crate::location_delegate::LocationDelegate>>,
    pub schedule_timer: Option<Retained<NSTimer>>,
    pub timer_target: Option<Retained<TimerTarget>>,
    pub poll_timer: Option<Retained<NSTimer>>,
    pub poll_target: Option<Retained<PollTarget>>,
}

pub type SharedState = Rc<RefCell<AppState>>;

impl fmt::Debug for AppState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppState")
            .field("system_auto_dark_mode", &self.system_auto_dark_mode)
            .field("schedule_type", &self.schedule_type)
            .field("custom_schedule", &self.custom_schedule)
            .field(
                "latest_brightness_schedule",
                &self.latest_brightness_schedule,
            )
            .field("night_shift_info", &self.night_shift_info)
            .field("recent_latitude", &self.recent_latitude)
            .field("recent_longitude", &self.recent_longitude)
            .field("is_dark_mode", &self.is_dark_mode)
            .field("is_daytime", &self.is_daytime)
            .finish_non_exhaustive()
    }
}

impl Default for AppState {
    fn default() -> Self {
        let system_auto_dark_mode = check_auto_dark_mode_sys();
        let (schedule_type, custom_schedule) = crate::config::load_config();
        let brightness_client = BrightnessSystemClient::init(BrightnessSystemClient::alloc());
        let schedule = get_brightness_schedule(&brightness_client);
        let manager = unsafe { CLLocationManager::new() };
        let is_daytime = if let Some(result) = is_daytime(&brightness_client) {
            result
        } else {
            schedule
                .as_ref()
                .and_then(|s| s.is_system_daytime)
                .unwrap_or(false)
        };
        let night_shift_info = get_night_shift_info();
        Self {
            system_auto_dark_mode,
            status_item: OnceCell::new(),
            schedule_submenu: OnceCell::new(),
            popup: OnceCell::new(),
            start_picker: OnceCell::new(),
            end_picker: OnceCell::new(),
            schedule_type: if system_auto_dark_mode {
                ScheduleType::Disabled
            } else {
                schedule_type
            },
            custom_schedule,
            brightness_client,
            latest_brightness_schedule: schedule,
            night_shift_info,
            recent_latitude: None,
            recent_longitude: None,
            is_dark_mode: check_dark_mode_sys(),
            is_daytime,
            location_manager: manager,
            location_delegate: OnceCell::new(),
            schedule_timer: None,
            timer_target: None,
            poll_timer: None,
            poll_target: None,
        }
    }
}

impl AppState {
    pub fn new() -> SharedState {
        println!("Initializing AppState...");
        let system_auto_dark_mode = check_auto_dark_mode_sys();
        let (schedule_type, custom_schedule) = crate::config::load_config();
        let brightness_client = BrightnessSystemClient::init(BrightnessSystemClient::alloc());
        let schedule = get_brightness_schedule(&brightness_client);
        let manager = unsafe { CLLocationManager::new() };
        let is_daytime = if let Some(result) = is_daytime(&brightness_client) {
            result
        } else {
            schedule
                .as_ref()
                .and_then(|s| s.is_system_daytime)
                .unwrap_or(false)
        };
        let night_shift_info = get_night_shift_info();
        Rc::new(RefCell::new(Self {
            system_auto_dark_mode,
            status_item: OnceCell::new(),
            schedule_submenu: OnceCell::new(),
            popup: OnceCell::new(),
            start_picker: OnceCell::new(),
            end_picker: OnceCell::new(),
            schedule_type: if system_auto_dark_mode {
                ScheduleType::Disabled
            } else {
                schedule_type
            },
            custom_schedule,
            brightness_client,
            latest_brightness_schedule: schedule,
            night_shift_info: night_shift_info,
            recent_latitude: None,
            recent_longitude: None,
            is_dark_mode: check_dark_mode_sys(),
            is_daytime,
            location_manager: manager,
            location_delegate: OnceCell::new(),
            schedule_timer: None,
            timer_target: None,
            poll_timer: None,
            poll_target: None,
        }))
    }
}

pub fn update_state_from_system_values(state: &SharedState) {
    // let mut state_mut = state.borrow_mut();
    let state = &mut *state.borrow_mut();
    let was_auto = state.system_auto_dark_mode;
    let is_auto = check_auto_dark_mode_sys();
    state.system_auto_dark_mode = is_auto;

    if is_auto && !was_auto {
        println!("System Auto Dark Mode was enabled. Disabling app schedule.");
        state.schedule_type = ScheduleType::Disabled;
    } else if !is_auto && was_auto {
        println!("System Auto Dark Mode was disabled. Restoring default schedule.");
        state.schedule_type = ScheduleType::SunsetSunrise;
    }

    let schedule = get_brightness_schedule(&state.brightness_client);
    state.latest_brightness_schedule = schedule.clone();

    let old_night_shift = state.night_shift_info.clone();
    let new_night_shift = get_night_shift_info();

    state.night_shift_info = new_night_shift.clone();

    if state.schedule_type == ScheduleType::NightShiftSync {
        if let (Some(old), Some(new)) = (&old_night_shift, &new_night_shift) {
            if old.is_enabled && !new.is_enabled {
                println!("Night Shift was disabled. Falling back to Sunset/Sunrise.");
                state.schedule_type = ScheduleType::SunsetSunrise;
            }
        }
    }

    state.recent_latitude = None;
    state.recent_longitude = None;

    state.is_dark_mode = check_dark_mode_sys();
    state.is_daytime = if let Some(result) = is_daytime(&state.brightness_client) {
        result
    } else {
        schedule
            .as_ref()
            .and_then(|s| s.is_system_daytime)
            .unwrap_or(false)
    };
}
