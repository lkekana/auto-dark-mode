#![deny(unsafe_op_in_unsafe_fn)]

use crate::location_delegate::LocationDelegate;
use crate::state::ScheduleType;
use crate::state::SharedState;
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSMenuItem};
use objc2_foundation::NSObjectProtocol;

pub struct MenuHandlerIvars {
    state: SharedState,
}

// Define an Objective-C target class to handle menu item clicks
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = MenuHandlerIvars]
    pub struct MenuHandler;

    unsafe impl NSObjectProtocol for MenuHandler {}

    impl MenuHandler {
        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&NSObject>) {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            app.terminate(None);
        }

        #[unsafe(method(requestLocation:))]
        fn request_location(&self, _sender: Option<&NSObject>) {
            let mtm = MainThreadMarker::from(self);
            let state = self.ivars().state.clone();
            unsafe {
                let manager = state.borrow().location_manager.clone();
                let delegate = LocationDelegate::new(mtm, state.clone());

                // Assign delegate (note: CLLocationManager holds a weak reference, so keep `delegate` alive)
                let proto = ProtocolObject::from_ref(&*delegate);
                manager.setDelegate(Some(proto));

                let _ = state.borrow_mut().location_delegate.set(delegate);

                // Request permission and begin updates
                manager.requestWhenInUseAuthorization();
                manager.startUpdatingLocation();
            }
        }

       #[unsafe(method(toggleScheduleMode:))]
        fn item_toggle_schedule_mode(&self, sender: &NSMenuItem) {
            let mtm = MainThreadMarker::from(self);
            // let app = NSApplication::sharedApplication(mtm);
            // app.terminate(None);

            let state = self.ivars().state.clone();
            let current_schedule_type = state.borrow().schedule_type;
            println!("current_schedule_type={:?}", current_schedule_type);

            let new_schedule_type = match sender.tag() as i32 {
                x if x == ScheduleType::SunsetSunrise as i32 => ScheduleType::SunsetSunrise,
                x if x == ScheduleType::NightShiftSync as i32 => ScheduleType::NightShiftSync,
                x if x == ScheduleType::CustomSchedule as i32 => ScheduleType::CustomSchedule,
                x if x == ScheduleType::Disabled as i32 => ScheduleType::Disabled,
                _ => {
                    eprintln!("Invalid schedule type tag: {}", sender.tag());
                    return;
                }
            };
            println!("Toggling mode to {:?}", new_schedule_type);

            state.borrow_mut().schedule_type = new_schedule_type;
            crate::config::save_config(&state);

            unsafe {
                if let Some(parent_menu) = sender.menu() {
                    for item in parent_menu.itemArray() {
                        if item.isSeparatorItem() {
                            continue;
                        }

                        if std::ptr::eq(&*item, sender) {
                            item.setState(NSControlStateValueOn);
                        } else {
                            item.setState(NSControlStateValueOff);
                        }
                    }
                }

                if let Some(status_item) = state.borrow().status_item.get() {
                    if let Some(main_menu) = status_item.menu(mtm) {
                        for item in main_menu.itemArray() {
                            if item.tag() == crate::menu_builder::NEXT_EVENT_ITEM_TAG {
                                let new_title = crate::menu_builder::get_next_event_text(&state.borrow());
                                item.setTitle(&objc2_foundation::NSString::from_str(&new_title));
                                break;
                            }
                        }
                    }
                }
            }
        }

        #[unsafe(method(toggleDarkLight:))]
        fn item_toggle_dark_light_mode(&self, sender: &NSMenuItem) {
            let state = self.ivars().state.clone();
            let current_is_dark_mode = state.borrow().is_dark_mode;
            println!("current_is_dark_mode={}", current_is_dark_mode);
            if current_is_dark_mode {
                println!("Changing to light mode");
            } else {
                println!("Changing to dark mode");
            }

            let new_mode = toggle_dark_light_mode(&state);

            let new_mode_text = format!(
                "Toggle {} Mode",
                if new_mode { "Light" } else { "Dark" }
            );
            let new_mode_title = objc2_foundation::NSString::from_str(&new_mode_text);
            sender.setTitle(&new_mode_title);
        }
    }
);

impl MenuHandler {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(MenuHandlerIvars { state });
        unsafe { msg_send![super(this), init] }
    }
}

pub fn toggle_dark_light_mode(state: &SharedState) -> bool {
    // let mut state = state.borrow_mut();
    let current_dark_mode = state.borrow().is_dark_mode;
    println!("current_dark_mode={}", current_dark_mode);
    let system_auto_dark_mode = state.borrow().system_auto_dark_mode;
    if system_auto_dark_mode {
        println!("System auto dark mode is enabled, we will disable and override it");
    }

    if system_auto_dark_mode {
        crate::appearance::disable_auto_dark_mode_sys();

        // set schedule type to SunsetSunrise (default)
        state.borrow_mut().schedule_type = ScheduleType::SunsetSunrise;
    }

    if current_dark_mode {
        crate::appearance::disable_dark_mode_sys();
    } else {
        crate::appearance::enable_dark_mode_sys();
    }

    let new_dark_mode = !current_dark_mode;
    println!("Toggling dark mode to {}", new_dark_mode);
    state.borrow_mut().is_dark_mode = new_dark_mode;

    if let Some(mtm) = objc2::MainThreadMarker::new() {
        if let Some(status_item) = state.borrow().status_item.get() {
            if let Some(button) = status_item.button(mtm) {
                let image = crate::utils::get_status_bar_icon(new_dark_mode);
                button.setImage(Some(&image));
            }
        }
    }

    new_dark_mode
}
