#![deny(unsafe_op_in_unsafe_fn)]

use crate::utils::nsdate_to_utc;
use chrono::{DateTime, Utc};
use log::{error, info, warn};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, extern_class, extern_methods};
use objc2_foundation::{NSDate, NSDictionary, NSNumber, NSObjectProtocol, NSString, ns_string};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone)]
pub struct BrightnessSchedule {
    pub sunrise: Option<DateTime<Utc>>,
    pub sunset: Option<DateTime<Utc>>,
    pub previous_sunrise: Option<DateTime<Utc>>,
    pub previous_sunset: Option<DateTime<Utc>>,
    pub next_sunrise: Option<DateTime<Utc>>,
    pub next_sunset: Option<DateTime<Utc>>,
    pub is_system_daytime: Option<bool>,
}

impl fmt::Debug for BrightnessSchedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BrightnessSchedule")
            .field("sunrise", &self.sunrise)
            .field("sunset", &self.sunset)
            .field("previous_sunrise", &self.previous_sunrise)
            .field("previous_sunset", &self.previous_sunset)
            .field("next_sunrise", &self.next_sunrise)
            .field("next_sunset", &self.next_sunset)
            .field("is_system_daytime", &self.is_system_daytime)
            .finish()
    }
}

// Link the private CoreBrightness framework
#[link(name = "CoreBrightness", kind = "framework")]
unsafe extern "C" {}

// Declare external Objective-C class
extern_class!(
    #[unsafe(super(NSObject))]
    #[derive(Debug, PartialEq, Eq, Hash)]
    pub struct BrightnessSystemClient;
);

unsafe impl NSObjectProtocol for BrightnessSystemClient {}

// Bind methods needed
extern_methods!(
    unsafe impl BrightnessSystemClient {
        #[unsafe(method_id(init))]
        pub fn init(this: Allocated<Self>) -> Retained<Self>;

        // Because the selector starts with "copy", objc2 automatically knows
        // it returns a +1 retained object.
        #[unsafe(method_id(copyPropertyForKey:))]
        pub fn copy_property_for_key(&self, key: &NSString) -> Option<Retained<AnyObject>>;

        // #[unsafe(method(registerNotificationBlock:forProperties:))]
        // pub fn register_notification_block_for_properties(
        //     &self,
        //     callback: &block2::Block<dyn Fn()>,
        //     properties: &NSArray<NSString>,
        // );
    }
);

pub fn get_brightness_schedule(
    client: &Retained<BrightnessSystemClient>,
) -> Option<BrightnessSchedule> {
    // let client = BrightnessSystemClient::init(BrightnessSystemClient::alloc());
    let key = ns_string!("BlueLightSunSchedule");
    let Some(prop) = client.copy_property_for_key(key) else {
        error!("Failed to retrieve BlueLightSunSchedule");
        eprintln!("Failed to retrieve BlueLightSunSchedule");
        return None;
    };

    let Ok(dict) = prop.downcast::<NSDictionary>() else {
        error!("Property was not an NSDictionary");
        eprintln!("Property was not an NSDictionary");
        return None;
    };

    let mut is_daylight: Option<bool> = None;
    let mut schedule: HashMap<String, Retained<NSDate>> = HashMap::new();

    for key in dict.keys() {
        if let (Some(value), Ok(k)) = (dict.objectForKey(&key), key.downcast::<NSString>()) {
            let key_str = k.to_string();

            if let Ok(v) = value.clone().downcast::<NSDate>() {
                schedule.insert(key_str, v);
            } else if let Ok(v) = value.downcast::<NSNumber>() {
                if key_str == "isDaylight" {
                    is_daylight = Some(v.as_bool());
                }
            }
        }
    }

    let result = Some(BrightnessSchedule {
        sunrise: nsdate_to_utc(schedule.get("sunrise").cloned()),
        sunset: nsdate_to_utc(schedule.get("sunset").cloned()),
        previous_sunrise: nsdate_to_utc(schedule.get("previousSunrise").cloned()),
        previous_sunset: nsdate_to_utc(schedule.get("previousSunset").cloned()),
        next_sunrise: nsdate_to_utc(schedule.get("nextSunrise").cloned()),
        next_sunset: nsdate_to_utc(schedule.get("nextSunset").cloned()),
        is_system_daytime: is_daylight,
    });
    if let Some(ref schedule) = result {
        info!("Sunrise: {:?}", schedule.sunrise);
        info!("Sunset: {:?}", schedule.sunset);
        info!("\nPrevious Sunrise: {:?}", schedule.previous_sunrise);
        info!("Previous Sunset: {:?}", schedule.previous_sunset);
        info!("\nNext Sunrise: {:?}", schedule.next_sunrise);
        info!("Next Sunset: {:?}", schedule.next_sunset);
        info!("Is Daytime: {:?}", schedule.is_system_daytime);
    }
    result
}

/// None = "this snapshot cannot decide for `now`" -> refetch / fall back.
// pub fn is_daytime_at(s: &BrightnessSchedule, now: DateTime<Utc>) -> Option<bool> {
//     let mut events: Vec<(DateTime<Utc>, bool)> = [
//         // bool: true = sunrise
//         (s.previous_sunrise, true),
//         (s.previous_sunset, false),
//         (s.sunrise, true),
//         (s.sunset, false),
//         (s.next_sunrise, true),
//         (s.next_sunset, false),
//     ]
//     .into_iter()
//     .filter_map(|(t, is_rise)| t.map(|t| (t, is_rise)))
//     .collect();

//     events.sort_by_key(|&(t, _)| t);

//     // Sunrise/sunset must strictly alternate (as the sun does), if not, then the data isn't what we expect and we can't make a decision.
//     if events.windows(2).any(|w| w[0].1 == w[1].1) {
//         return None;
//     }

//     // The window must bracket `now` (time is between sunrise & sunset, or vice versa): something known in the past AND in the future.
//     let most_recent_past_event = events.iter().rev().find(|&&(t, _)| t <= now)?;
//     if events.last()?.0 <= now {
//         return None; // data is received is stale: nothing known after `now`
//     }
//     Some(most_recent_past_event.1) // day if and only if the most recent event is a sunrise
// }

pub fn is_daytime_at(s: &BrightnessSchedule, now: DateTime<Utc>) -> Option<bool> {
    let events = [
        (s.previous_sunrise, true),
        (s.previous_sunset, false),
        (s.sunrise, true),
        (s.sunset, false),
        (s.next_sunrise, true),
        (s.next_sunset, false),
    ];

    let mut latest_past_event: Option<(DateTime<Utc>, bool)> = None;
    let mut has_future_event = false;

    for (time, is_rise) in events {
        if let Some(t) = time {
            if t <= now {
                if let Some((latest_t, _)) = latest_past_event {
                    if t > latest_t {
                        latest_past_event = Some((t, is_rise));
                    }
                } else {
                    latest_past_event = Some((t, is_rise));
                }
            } else {
                has_future_event = true;
            }
        }
    }

    if !has_future_event {
        return None; // Data is stale
    }

    latest_past_event.map(|(_, is_rise)| is_rise)
}

pub fn is_daytime(
    schedule: Option<BrightnessSchedule>,
    client: &Retained<BrightnessSystemClient>,
) -> Option<bool> {
    let schedule = schedule.or_else(|| get_brightness_schedule(client))?;
    let now = Utc::now();
    if let Some(day) = is_daytime_at(&schedule, now) {
        // Cross-check against the system's own flag (same snapshot, so this catches
        // semantic surprises, not staleness).
        if let Some(sys) = schedule.is_system_daytime {
            if sys != day {
                warn!("sun-schedule disagrees with isDaylight; investigate");
                eprintln!("sun-schedule disagrees with isDaylight; investigate");
            }
        }
        return Some(day);
    }
    // Couldn't decide (stale/malformed): ask once more with a fresh client, then give up.
    let new_schedule = get_brightness_schedule(client)?;
    is_daytime_at(&new_schedule, Utc::now())
}
