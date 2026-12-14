#![deny(unsafe_op_in_unsafe_fn)]

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{Bool, NSObject};
use objc2::{AnyThread, Encode, Encoding, RefEncode, extern_class, extern_methods};
use objc2_foundation::NSObjectProtocol;
use std::cell::OnceCell;

#[link(name = "CoreBrightness", kind = "framework")]
unsafe extern "C" {}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Time {
    pub hour: i32,
    pub minute: i32,
}

unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct("?", &[i32::ENCODING, i32::ENCODING]);
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Schedule {
    pub from: Time,
    pub to: Time,
}

unsafe impl Encode for Schedule {
    const ENCODING: Encoding = Encoding::Struct("?", &[Time::ENCODING, Time::ENCODING]);
}

unsafe impl RefEncode for BlueLightStatus {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct BlueLightStatus {
    /// On my laptop this is always true, regardless of whether Night Shift is enabled or not in System Preferences, or with different schedule types, or different times of day. Idk
    pub active: Bool,
    /// Whether Night Shift is currently enabled. This is true when the screen is warming
    pub enabled: Bool,
    /// Whether the sunrise/sunset location data is valid
    pub sun_schedule_permitted: Bool,
    /// Schedule mode: 0 = Off, 1 = Sunset to Sunrise, 2 = Custom
    pub mode: i32,
    /// Custom start and end times (used when mode == 2)
    pub schedule: Schedule,
    /// Bitmask of flags indicating why Night Shift may be temporarily disabled
    pub disable_flags: u64,
    /// Trailing boolean that objc2 expects (no idea what it's for)
    pub extra: Bool,
}

unsafe impl Encode for BlueLightStatus {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[
            Bool::ENCODING,
            Bool::ENCODING,
            Bool::ENCODING,
            i32::ENCODING,
            Schedule::ENCODING,
            u64::ENCODING,
            Bool::ENCODING,
        ],
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightShiftSchedule {
    Off,
    SunsetToSunrise,
    Custom { from: (i32, i32), to: (i32, i32) },
    Unknown(i32),
}

#[derive(Debug, Clone, Copy)]
pub struct NightShiftInfo {
    // pub is_warming: bool,
    pub schedule_is_off: bool,
    pub schedule: NightShiftSchedule,
}

extern_class!(
    #[unsafe(super(NSObject))]
    #[derive(Debug, PartialEq, Eq, Hash)]
    pub struct CBBlueLightClient;
);

unsafe impl NSObjectProtocol for CBBlueLightClient {}

extern_methods!(
    unsafe impl CBBlueLightClient {
        #[unsafe(method_id(init))]
        pub fn init(this: Allocated<Self>) -> Retained<Self>;

        #[unsafe(method(supportsBlueLightReduction))]
        pub fn supports_blue_light_reduction() -> bool;

        #[unsafe(method(getBlueLightStatus:))]
        pub unsafe fn get_blue_light_status(&self, status: *mut BlueLightStatus) -> bool;
    }
);

pub fn get_night_shift_info(
    client: &Retained<CBBlueLightClient>,
    supports_blue_light_reduction: &OnceCell<bool>,
) -> Option<NightShiftInfo> {
    let blue_light_reduction_supported = supports_blue_light_reduction
        .get_or_init(|| CBBlueLightClient::supports_blue_light_reduction());
    if !*blue_light_reduction_supported {
        log::warn!("Night Shift is not supported on this device.");
        return None;
    }

    let mut status = BlueLightStatus::default();
    let ok = unsafe { client.get_blue_light_status(&mut status) };
    if !ok {
        log::error!("Failed to get Night Shift status.");
        return None;
    }
    log::debug!("Night Shift status: {:?}", status);
    // println!("Night Shift status: {:?}", status);
    // println!(
    //     "Night Shift Info. Enabled: {}, Active: {}",
    //     status.enabled.as_bool(),
    //     status.active.as_bool()
    // );

    let schedule = match status.mode {
        0 => NightShiftSchedule::Off,
        1 => NightShiftSchedule::SunsetToSunrise,
        2 => NightShiftSchedule::Custom {
            from: (status.schedule.from.hour, status.schedule.from.minute),
            to: (status.schedule.to.hour, status.schedule.to.minute),
        },
        other => NightShiftSchedule::Unknown(other),
    };

    Some(NightShiftInfo {
        // is_warming: status.enabled.as_bool(),
        schedule_is_off: matches!(schedule, NightShiftSchedule::Off),
        schedule,
    })
}
