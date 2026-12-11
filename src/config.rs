use crate::state::{AppState, ScheduleType};
use log::info;
use objc2_foundation::NSBundle;
use objc2_foundation::{NSUserDefaults, ns_string};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomSchedule {
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}

pub fn load_config() -> (ScheduleType, Option<CustomSchedule>, ScheduleType) {
    let bundle = NSBundle::mainBundle();
    if let Some(id) = bundle.bundleIdentifier() {
        info!("Bundle ID: {}", id);
    } else {
        info!("No bundle identifier found.");
    }

    let defaults = NSUserDefaults::standardUserDefaults();

    // integerForKey returns 0 if the key doesn't exist.
    // so, SunsetSunrise is the default if the key doesn't exist or has an invalid value.
    let type_int = defaults.integerForKey(ns_string!("ScheduleType"));
    let schedule_type = match type_int {
        1 => ScheduleType::NightShiftSync,
        2 => ScheduleType::CustomSchedule,
        3 => ScheduleType::Disabled,
        _ => ScheduleType::SunsetSunrise,
    };

    let last_used_type_int = defaults.integerForKey(ns_string!("LastUsedScheduleType"));
    let last_used_schedule_type = match last_used_type_int {
        1 => ScheduleType::NightShiftSync,
        2 => ScheduleType::CustomSchedule,
        3 => ScheduleType::Disabled,
        _ => ScheduleType::SunsetSunrise,
    };

    let (start_hour, start_minute, end_hour, end_minute) = (
        defaults.integerForKey(ns_string!("CustomStartH")) as u8,
        defaults.integerForKey(ns_string!("CustomStartM")) as u8,
        defaults.integerForKey(ns_string!("CustomEndH")) as u8,
        defaults.integerForKey(ns_string!("CustomEndM")) as u8,
    );

    // if all values are 0 (unset), or any value is out of range, return None for custom schedule
    if (start_hour == 0 && start_minute == 0 && end_hour == 0 && end_minute == 0)
        || start_hour > 23
        || start_minute > 59
        || end_hour > 23
        || end_minute > 59
    {
        return (schedule_type, None, last_used_schedule_type);
    }

    let custom = Some(CustomSchedule {
        start_hour,
        start_minute,
        end_hour,
        end_minute,
    });

    (schedule_type, custom, last_used_schedule_type)
}

pub fn save_config(state: &AppState) {
    let defaults = NSUserDefaults::standardUserDefaults();

    let schedule_type = state.schedule_type;
    defaults.setInteger_forKey(schedule_type as isize, ns_string!("ScheduleType"));

    let last_used_schedule_type = state.last_used_schedule_type;
    defaults.setInteger_forKey(
        last_used_schedule_type as isize,
        ns_string!("LastUsedScheduleType"),
    );

    let custom = state.custom_schedule;
    if let Some(c) = custom {
        defaults.setInteger_forKey(c.start_hour as isize, ns_string!("CustomStartH"));
        defaults.setInteger_forKey(c.start_minute as isize, ns_string!("CustomStartM"));
        defaults.setInteger_forKey(c.end_hour as isize, ns_string!("CustomEndH"));
        defaults.setInteger_forKey(c.end_minute as isize, ns_string!("CustomEndM"));
    }
}
