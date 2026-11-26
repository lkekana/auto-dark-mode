#![deny(unsafe_op_in_unsafe_fn)]

use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{AnyThread, Encode, Encoding, RefEncode, extern_class, extern_methods};
use objc2_foundation::NSObjectProtocol;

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
    /// Whether Night Shift is enabled (either manually or via a schedule)
    pub enabled: objc2::runtime::Bool,
    /// Whether Night Shift is currently active (warming the screen right now)
    pub active: objc2::runtime::Bool,
    /// Whether the sunrise/sunset location data is valid
    pub sun_schedule_permitted: objc2::runtime::Bool,
    /// Schedule mode: 0 = Off, 1 = Sunset to Sunrise, 2 = Custom
    pub mode: i32,
    /// Custom start and end times (used when mode == 2)
    pub schedule: Schedule,
    /// Bitmask of flags indicating why Night Shift may be temporarily disabled
    pub disable_flags: u64,
    /// Trailing boolean that objc2 expects (no idea what it's for)
    pub extra: objc2::runtime::Bool,
}

unsafe impl Encode for BlueLightStatus {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[
            objc2::runtime::Bool::ENCODING,
            objc2::runtime::Bool::ENCODING,
            objc2::runtime::Bool::ENCODING,
            i32::ENCODING,
            Schedule::ENCODING,
            u64::ENCODING,
            objc2::runtime::Bool::ENCODING,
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
    pub is_enabled: bool,
    pub is_active: bool,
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
        pub fn init(this: objc2::rc::Allocated<Self>) -> Retained<Self>;

        #[unsafe(method(supportsBlueLightReduction))]
        pub fn supports_blue_light_reduction() -> bool;

        #[unsafe(method(getBlueLightStatus:))]
        pub unsafe fn get_blue_light_status(&self, status: *mut BlueLightStatus) -> bool;
    }
);

pub fn get_night_shift_info() -> Option<NightShiftInfo> {
    println!("Checking Night Shift status...");
    println!(
        "Supports Night Shift: {}",
        CBBlueLightClient::supports_blue_light_reduction()
    );
    if !CBBlueLightClient::supports_blue_light_reduction() {
        return None;
    }

    let client = CBBlueLightClient::init(CBBlueLightClient::alloc());
    let mut status = BlueLightStatus::default();

    let ok = unsafe { client.get_blue_light_status(&mut status) };
    if !ok {
        return None;
    }

    println!("Retrieved BlueLightStatus");
    println!("Status: {:?}", status);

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
        is_enabled: status.enabled.as_bool(),
        is_active: status.active.as_bool(),
        schedule,
    })
}
