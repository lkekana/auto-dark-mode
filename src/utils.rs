use chrono::{DateTime, Utc};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::NSImage;
use objc2_foundation::{NSData, NSDate, NSSize};
use std::cell::OnceCell;

thread_local! {
    static SUN: OnceCell<Retained<NSImage>> = const {OnceCell::new()};
    static MOON_STAR: OnceCell<Retained<NSImage>> = const {OnceCell::new()};
}

pub fn load_png_as_nsimage(png_bytes: &[u8]) -> Retained<NSImage> {
    let ns_data = NSData::with_bytes(png_bytes);

    // Initialize NSImage from NSData
    let image = NSImage::initWithData(NSImage::alloc(), &ns_data)
        .expect("Failed to decode PNG into NSImage");

    // Configure size (18x18 points is standard for macOS menu bar icons)
    image.setSize(NSSize::new(18.0, 18.0));

    // Make it a template image so macOS automatically tints it for Light/Dark mode
    image.setTemplate(true);

    image
}

pub fn get_status_bar_icon(is_dark_mode: bool) -> Retained<NSImage> {
    // let icon_bytes: &[u8] = if is_dark_mode {
    //     include_bytes!("../assets/moon-star.png")
    // } else {
    //     include_bytes!("../assets/sun.png")
    // };

    // load_png_as_nsimage(icon_bytes)
    if is_dark_mode {
        MOON_STAR.with(|cell| {
            cell.get_or_init(|| load_png_as_nsimage(include_bytes!("../assets/moon-star.png")))
                .clone()
        })
    } else {
        SUN.with(|cell| {
            cell.get_or_init(|| load_png_as_nsimage(include_bytes!("../assets/sun.png")))
                .clone()
        })
    }
}

pub fn nsdate_to_utc(date: Option<Retained<NSDate>>) -> Option<DateTime<Utc>> {
    date.and_then(|d| {
        let time_interval = d.timeIntervalSince1970();

        // Reject NaN/inf and NSDate's distantPast/distantFuture sentinels ("no event", polar).
        // distantPast = -62_135_596_800.0, distantFuture = 253_402_300_800.0
        if !time_interval.is_finite()
            || time_interval == -62_135_596_800.0
            || time_interval == 253_402_300_800.0
        {
            return None;
        }
        DateTime::<Utc>::from_timestamp_micros((time_interval * 1_000_000.0).round() as i64)
    })
}
