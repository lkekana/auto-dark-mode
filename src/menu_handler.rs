#![deny(unsafe_op_in_unsafe_fn)]

use crate::appearance::toggle_dark_light_mode;
use crate::event_handlers::simple_refresh;
use crate::launch_agent;
use crate::menu_builder::theme_toggle_item_title;
use crate::state::{ScheduleType, SharedState};
use log::{error, info};
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSMenuItem};
use objc2_foundation::{NSObjectProtocol, NSString};

pub struct MenuHandlerIvars {
    state: SharedState,
}

// Define an Objective-C target class to handle menu item clicks
define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ADMMenuHandler"]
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

        #[unsafe(method(toggleScheduleMode:))]
        fn item_toggle_schedule_mode(&self, sender: &NSMenuItem) {
            let state = self.ivars().state.clone();
            let current_schedule_type = state.borrow().schedule_type;
            state.borrow_mut().last_used_schedule_type = current_schedule_type;

            let new_schedule_type = match sender.tag() as i32 {
                x if x == ScheduleType::SunsetSunrise as i32 => ScheduleType::SunsetSunrise,
                x if x == ScheduleType::NightShiftSync as i32 => ScheduleType::NightShiftSync,
                x if x == ScheduleType::CustomSchedule as i32 => ScheduleType::CustomSchedule,
                x if x == ScheduleType::Disabled as i32 => ScheduleType::Disabled,
                _ => {
                    error!("Invalid schedule type tag: {}", sender.tag());
                    eprintln!("Invalid schedule type tag: {}", sender.tag());
                    return;
                }
            };

            state.borrow_mut().schedule_type = new_schedule_type;
            crate::config::save_config(&state.borrow().clone());
            simple_refresh(&state);
        }

        #[unsafe(method(toggleDarkLight:))]
        fn item_toggle_dark_light_mode(&self, sender: &NSMenuItem) {
            let state = self.ivars().state.clone();
            let new_mode = toggle_dark_light_mode(&state);
            let system_auto_dark_mode = state.borrow().system_auto_dark_mode;
            let new_mode_title = NSString::from_str(&theme_toggle_item_title(new_mode, system_auto_dark_mode));
            sender.setTitle(&new_mode_title);
        }

        #[unsafe(method(togglePause:))]
        fn item_toggle_pause(&self, sender: &NSMenuItem) {
            let state = self.ivars().state.clone();
            let previously_disable_until = state.borrow().schedule_paused_until;
            let new_schedule_paused_until = match previously_disable_until {
                Some(dt) => {
                    info!(
                        "Re-enabling schedule (was paused until {})",
                        dt,
                    );
                    None
                }
                None => {
                    let next_event_time = crate::scheduler::get_next_event_time(&state.borrow());
                    match next_event_time {
                        Some(dt) => {
                            toggle_dark_light_mode(&state);
                            info!(
                                "Pausing schedule until next event at {}",
                                dt
                            );
                            Some(dt)
                        }
                        None => {
                            info!("No upcoming events found, dunno when to re-enable. Not doing anything.");
                            None
                        }
                    }
                }
            };
            state.borrow_mut().schedule_paused_until = new_schedule_paused_until;
            crate::config::save_config(&state.borrow().clone());
            simple_refresh(&state);
        }

        #[unsafe(method(toggleOpenAtLogin:))]
        fn item_toggle_open_at_login(&self, sender: &NSMenuItem) {
            let launch_agent_enabled = launch_agent::is_enabled();
            let result = if launch_agent_enabled {
                info!("Disabling launch agent (open at login)");
                launch_agent::disable()
            } else {
                info!("Enabling launch agent (open at login)");
                launch_agent::enable()
            };
            if result.is_err() {
                error!("Failed to toggle launch agent: {:?}", result);
            }
            else {
                sender.setState(if launch_agent::is_enabled() { NSControlStateValueOn } else { NSControlStateValueOff });
            }
        }
    }
);

impl MenuHandler {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(MenuHandlerIvars { state });
        unsafe { msg_send![super(this), init] }
    }
}
