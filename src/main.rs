#![deny(unsafe_op_in_unsafe_fn)]

mod app_delegate;
mod menu_handler;
mod location_delegate;
mod brightness;
mod appearance;

use objc2::runtime::ProtocolObject ;
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly, sel, 
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSVariableStatusItemLength,
};
use objc2_core_location::
    CLLocationManager
;
use objc2_foundation::{
    NSData, NSDate, NSRunLoop, NSSize, ns_string, 
};


fn main() {
    let mtm = MainThreadMarker::new().unwrap();

    let app = NSApplication::sharedApplication(mtm);
    // let delegate = Delegate::new(mtm);
    // app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    // Hide the app icon from the macOS Dock (menu-bar-only app)
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    // 2. Create the status bar item (keep `status_item` in scope so it isn't dropped!)
    let status_bar = NSStatusBar::systemStatusBar();
    let status_item = status_bar.statusItemWithLength(NSVariableStatusItemLength);

    if let Some(button) = status_item.button(mtm) {
        button.setTitle(ns_string!("Rust"));
        let png_bytes: &[u8] = include_bytes!("../assets/sun.png");
        let ns_data = NSData::with_bytes(png_bytes);

        // 2. Initialize NSImage from NSData
        let image = NSImage::initWithData(NSImage::alloc(), &ns_data)
            .expect("Failed to decode PNG into NSImage");

        // 3. Configure size (18x18 points is standard for macOS menu bar icons)
        image.setSize(NSSize::new(18.0, 18.0));

        // Optional: Make it a template image so macOS automatically tints it for Light/Dark mode
        image.setTemplate(true);

        button.setImage(Some(&image));
    }

    // 3. Build the dropdown menu and attach the target/action
    let menu = NSMenu::new(mtm);
    let handler = menu_handler::MenuHandler::new(mtm);

    let quit_item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Quit"),
            Some(sel!(quitApp:)),
            ns_string!("q"),
        )
    };
    unsafe { quit_item.setTarget(Some(&handler)) };
    menu.addItem(&quit_item);

    let request_location_item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Request Location"),
            Some(sel!(requestLocation:)),
            ns_string!("l"),
        )
    };
    unsafe { request_location_item.setTarget(Some(&handler)) };
    menu.addItem(&request_location_item);

    status_item.setMenu(Some(&menu));

    unsafe {
        let manager = CLLocationManager::new();
        let delegate = location_delegate::LocationDelegate::new(mtm);

        // Assign delegate (note: CLLocationManager holds a weak reference, so keep `delegate` alive)
        let proto = ProtocolObject::from_ref(&*delegate);
        manager.setDelegate(Some(proto));

        // Request permission and begin updates
        manager.requestWhenInUseAuthorization();
        manager.startUpdatingLocation();

        // Keep the main RunLoop alive to receive delegate callbacks (for CLI/standalone apps)
        let run_loop = NSRunLoop::mainRunLoop();
        let future = NSDate::dateWithTimeIntervalSinceNow(10.0);
        run_loop.runUntilDate(&future);
    }

    if let Some(daytime) = brightness::is_daytime() {
        if daytime {
            println!("It is currently daytime.");
        } else {
            println!("It is currently nighttime.");
        }
    } else {
        println!("Could not determine if it is daytime or nighttime.");
    }

    let dark_mode = appearance::check_dark_mode_obj2(mtm);
        if dark_mode {
            println!("Dark mode is enabled.");
        } else {
            println!("Dark mode is not enabled.");
        }
    
    let mut is_dark = unsafe { appearance::SLSGetAppearanceThemeLegacy().as_bool() };
    println!("SLS Dark mode: is_dark={}", is_dark);
    println!("SLS Auto Dark mode: is_auto={}", unsafe { appearance::check_auto_dark_mode_sys() });
    // unsafe { appearance::SLSSetAppearanceThemeLegacy( objc2::runtime::Bool::YES ) };
    // is_dark = unsafe { appearance::SLSGetAppearanceThemeLegacy().as_bool() };
    // println!("SLS Dark mode after change: is_dark={}", is_dark);

    // std::thread::sleep(std::time::Duration::from_secs(1));
    // unsafe { appearance::SLSSetAppearanceThemeLegacy( objc2::runtime::Bool::NO ) };

    app.run();
}
