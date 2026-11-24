use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSImage, NSMenu, NSMenuItem, NSStatusBar,
    NSVariableStatusItemLength,
};
use objc2_core_location::CLLocationManager;
use objc2_foundation::{NSData, NSDate, NSRunLoop, NSSize, ns_string};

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
    let icon_bytes: &[u8] = if is_dark_mode {
        include_bytes!("../assets/moon-star.png")
    } else {
        include_bytes!("../assets/sun.png")
    };

    load_png_as_nsimage(icon_bytes)
}
