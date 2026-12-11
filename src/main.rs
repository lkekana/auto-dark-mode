#![deny(unsafe_op_in_unsafe_fn)]

mod app_delegate;
mod appearance;
mod brightness;
mod config;
mod event_handlers;
mod location_delegate;
mod menu_builder;
mod menu_handler;
mod night_shift;
mod scheduler;
mod state;
mod utils;

use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSStatusBar, NSVariableStatusItemLength,
};
use objc2_foundation::{NSDate, NSRunLoop, ns_string};
use state::AppState;

fn main() {
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    let shared_state = AppState::new();
    event_handlers::simple_refresh(&shared_state.clone());
    let is_dark_mode = shared_state.borrow().is_dark_mode;

    let delegate = app_delegate::Delegate::new(mtm, shared_state.clone());
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    // Hide the app icon from the macOS Dock (menu-bar-only app)
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    // 2. Create the status bar item (keep `status_item` in scope so it isn't dropped!)
    let status_bar = NSStatusBar::systemStatusBar();
    let status_item = status_bar.statusItemWithLength(NSVariableStatusItemLength);
    let _ = shared_state.borrow().status_item.set(status_item.clone());

    if let Some(button) = status_item.button(mtm) {
        button.setTitle(ns_string!("Rust"));
        let image = utils::get_status_bar_icon(is_dark_mode);
        button.setImage(Some(&image));
    }

    let (menu, menu_handler, delegate) = menu_builder::build_menu(mtm, &shared_state, delegate);
    status_item.setMenu(Some(&menu));

    // unsafe {
    //     let manager = shared_state.borrow().location_manager.clone();
    //     let delegate = location_delegate::LocationDelegate::new(mtm, shared_state.clone());

    //     // Assign delegate (note: CLLocationManager holds a weak reference, so keep `delegate` alive)
    //     let proto = ProtocolObject::from_ref(&*delegate);
    //     manager.setDelegate(Some(proto));

    //     // Request permission and begin updates
    //     manager.requestWhenInUseAuthorization();
    //     manager.startUpdatingLocation();

    //     // Keep the main RunLoop alive to receive delegate callbacks (for CLI/standalone apps)
    //     let run_loop = NSRunLoop::mainRunLoop();
    //     let future = NSDate::dateWithTimeIntervalSinceNow(10.0);
    //     run_loop.runUntilDate(&future);
    // }

    // timer (every 60s) for Night Shift polling
    scheduler::setup_poll_timer(&shared_state, mtm);

    let _keep_alive = (menu_handler, delegate);
    app.run();
}
