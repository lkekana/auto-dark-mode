use crate::state::{ScheduleType, SharedState};
use objc2_foundation::{NSUserDefaults, ns_string};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomSchedule {
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}

pub fn load_config() -> (ScheduleType, Option<CustomSchedule>) {
    let defaults = unsafe { NSUserDefaults::standardUserDefaults() };
    
    // integerForKey returns 0 if the key doesn't exist.
    // so, SunsetSunrise is the default if the key doesn't exist or has an invalid value.
    let type_int = unsafe { defaults.integerForKey(ns_string!("ScheduleType")) };
    let schedule_type = match type_int {
        1 => ScheduleType::NightShiftSync,
        2 => ScheduleType::CustomSchedule,
        3 => ScheduleType::Disabled,
        _ => ScheduleType::SunsetSunrise,
    };

    let custom = if schedule_type == ScheduleType::CustomSchedule {
        Some(CustomSchedule {
            start_hour: unsafe { defaults.integerForKey(ns_string!("CustomStartH")) } as u8,
            start_minute: unsafe { defaults.integerForKey(ns_string!("CustomStartM")) } as u8,
            end_hour: unsafe { defaults.integerForKey(ns_string!("CustomEndH")) } as u8,
            end_minute: unsafe { defaults.integerForKey(ns_string!("CustomEndM")) } as u8,
        })
    } else {
        None
    };

    (schedule_type, custom)
}

pub fn save_config(state: &SharedState) {
    let defaults = unsafe { NSUserDefaults::standardUserDefaults() };
    let state_borrow = state.borrow();
    let schedule_type = state_borrow.schedule_type;
    let custom = state_borrow.custom_schedule;
    unsafe {
        defaults.setInteger_forKey(schedule_type as isize, ns_string!("ScheduleType"));
        if let Some(c) = custom {
            defaults.setInteger_forKey(c.start_hour as isize, ns_string!("CustomStartH"));
            defaults.setInteger_forKey(c.start_minute as isize, ns_string!("CustomStartM"));
            defaults.setInteger_forKey(c.end_hour as isize, ns_string!("CustomEndH"));
            defaults.setInteger_forKey(c.end_minute as isize, ns_string!("CustomEndM"));
        }
    }
}