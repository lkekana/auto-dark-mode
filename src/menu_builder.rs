// src/menu_builder.rs
use crate::app_delegate::Delegate;
use crate::menu_handler::MenuHandler;
use crate::night_shift::NightShiftSchedule;
use crate::scheduler;
use crate::state::{AppState, ScheduleType, SharedState};
use chrono::Local;
use chrono::Timelike;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuItem};
use objc2_foundation::{NSString, ns_string};

pub const NEXT_EVENT_ITEM_TAG: isize = 9999;
pub const TOGGLE_ITEM_TAG: isize = 9998;

pub fn get_next_event_text(state: &AppState) -> String {
    let schedule_type = state.schedule_type;
    let latest_schedule = state.latest_brightness_schedule.as_ref();
    let night_shift_info = state.night_shift_info.as_ref();
    let is_daytime = state.is_daytime;

    if let (Some(schedule), Some(night_shift_info)) = (latest_schedule, night_shift_info) {
        match schedule_type {
            ScheduleType::Disabled => {
                if state.system_auto_dark_mode {
                    "Schedule Disabled: System Appearance is Auto".to_string()
                } else {
                    "Schedule Disabled".to_string()
                }
            }

            ScheduleType::NightShiftSync => {
                if !night_shift_info.is_enabled
                    || night_shift_info.schedule == NightShiftSchedule::Off
                {
                    "Schedule Disabled: Night Shift is Off".to_string()
                } else {
                    match night_shift_info.schedule {
                        NightShiftSchedule::SunsetToSunrise => {
                            let (next_time, event_name) = if is_daytime {
                                let next = scheduler::next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                                (next, "Sunset")
                            } else {
                                let next = scheduler::next_event_from_schedule(schedule.sunrise, schedule.next_sunrise);
                                (next, "Sunrise")
                            };

                            let time_str = next_time
                                .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                                .unwrap_or_else(|| "Unknown".to_string());

                            let mode_text = match event_name {
                                "Sunrise" => "Light",
                                "Sunset" => "Dark",
                                _ => {
                                    if state.is_dark_mode {
                                        "Light"
                                    } else {
                                        "Dark"
                                    }
                                }
                            };

                            format!("{} Mode at {} ({})", mode_text, time_str, event_name)
                        }
                        NightShiftSchedule::Custom { from, to } => {
                            let active = night_shift_info.is_active;
                            format!(
                                "{} Mode at {:02}:{:02}",
                                if active { "Light" } else { "Dark" },
                                if active { to.0 } else { from.0 },
                                if active { to.1 } else { from.1 }
                            )
                        }
                        _ => "Night Shift Sync: Unknown Schedule".to_string(),
                    }
                }
            }

            ScheduleType::CustomSchedule => {
                if let Some(custom) = state.custom_schedule {
                    let now = Local::now();

                    let now_mins = now.hour() * 60 + now.minute();
                    let start_mins = custom.start_hour as u32 * 60 + custom.start_minute as u32;
                    let end_mins = custom.end_hour as u32 * 60 + custom.end_minute as u32;

                    let dark_mode_active = if start_mins <= end_mins {
                        now_mins >= start_mins && now_mins < end_mins
                    } else {
                        now_mins >= start_mins || now_mins < end_mins
                    };

                    format!(
                        "{} Mode at {:02}:{:02}",
                        if dark_mode_active { "Light" } else { "Dark" },
                        if dark_mode_active {
                            custom.end_hour
                        } else {
                            custom.start_hour
                        },
                        if dark_mode_active {
                            custom.end_minute
                        } else {
                            custom.start_minute
                        }
                    )
                } else {
                    "Disabled: Custom Schedule not set".to_string()
                }
            }

            ScheduleType::SunsetSunrise => {
                let (next_time, event_name) = if is_daytime {
                    let next = scheduler::next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                    (next, "Sunset")
                } else {
                    let next = scheduler::next_event_from_schedule(schedule.sunrise, schedule.next_sunrise);
                    (next, "Sunrise")
                };

                let time_str = next_time
                    .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                    .unwrap_or_else(|| "Unknown".to_string());

                let mode_text = match event_name {
                    "Sunrise" => "Light",
                    "Sunset" => "Dark",
                    _ => {
                        if state.is_dark_mode {
                            "Light"
                        } else {
                            "Dark"
                        }
                    }
                };

                format!("{} Mode at {} ({})", mode_text, time_str, event_name)
            } // _ => "Unknown Schedule Type".to_string(),
        }
    } else {
        "Loading schedule...".to_string()
    }
}

pub fn toggle_item_title(is_dark_mode: bool, system_auto_dark_mode: bool) -> String {
    format!(
        "Toggle {} Mode{}",
        if is_dark_mode { "Light" } else { "Dark" },
        if system_auto_dark_mode {
            " (Override System Auto Mode)"
        } else {
            ""
        }
    )
}

pub fn build_menu(
    mtm: MainThreadMarker,
    shared_state: &SharedState,
    delegate: Retained<Delegate>,
) -> (Retained<NSMenu>, Retained<MenuHandler>, Retained<Delegate>) {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let menu_handler = MenuHandler::new(mtm, shared_state.clone());

    // Next Event Item
    let next_event_item = NSMenuItem::new(mtm);
    next_event_item.setEnabled(false);
    next_event_item.setTag(NEXT_EVENT_ITEM_TAG);
    let next_event_text = get_next_event_text(&shared_state.borrow());
    next_event_item.setTitle(&NSString::from_str(&next_event_text));
    menu.addItem(&next_event_item);
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    // Schedule Mode Submenu
    let submenu = NSMenu::new(mtm);
    submenu.setAutoenablesItems(false);
    shared_state
        .borrow()
        .schedule_submenu
        .set(submenu.clone())
        .unwrap_or_else(|_| panic!("Failed to set schedule_submenu"));

    let mode_setter_item = NSMenuItem::new(mtm);
    mode_setter_item.setTitle(ns_string!("Schedule Mode"));
    mode_setter_item.setSubmenu(Some(&submenu));
    menu.addItem(&mode_setter_item);

    let current_schedule_type = shared_state.borrow().schedule_type;
    let night_shift_info = shared_state.borrow().night_shift_info.clone();
    let system_auto_dark_mode = shared_state.borrow().system_auto_dark_mode;

    let sunset_sunrise_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Dark Mode at Sunset"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        if system_auto_dark_mode {
            item.setEnabled(false);
        }
        item.setTarget(Some(&menu_handler));
        item.setTag(ScheduleType::SunsetSunrise as isize);
        item.setState(if current_schedule_type == ScheduleType::SunsetSunrise {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        item
    };
    submenu.addItem(&sunset_sunrise_mode_toggle);

    let night_shift_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Sync with Night Shift"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        let mut enabled = true;
        if let Some(info) = &night_shift_info {
            if !info.is_enabled || info.schedule == NightShiftSchedule::Off || system_auto_dark_mode
            {
                enabled = false;
            }
        } else {
            enabled = false;
        }

        item.setTarget(Some(&menu_handler));
        item.setTag(ScheduleType::NightShiftSync as isize);
        item.setState(if current_schedule_type == ScheduleType::NightShiftSync {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        if !enabled {
            item.setEnabled(false);
        }
        item
    };
    submenu.addItem(&night_shift_mode_toggle);

    let custom_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Custom Schedule"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        if system_auto_dark_mode {
            item.setEnabled(false);
        }
        item.setTarget(Some(&menu_handler));
        item.setTag(ScheduleType::CustomSchedule as isize);
        item.setState(if current_schedule_type == ScheduleType::CustomSchedule {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        item
    };
    submenu.addItem(&custom_mode_toggle);

    let disabled_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Disable"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        if system_auto_dark_mode {
            item.setEnabled(false);
        }
        item.setTarget(Some(&menu_handler));
        item.setTag(ScheduleType::Disabled as isize);
        item.setState(if current_schedule_type == ScheduleType::Disabled {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        item
    };
    submenu.addItem(&disabled_mode_toggle);

    // let theme_item = unsafe { NSMenuItem::new(mtm) };
    // theme_item.setEnabled(false);
    // let theme_state = format!(
    //     "Dark Mode: {}",
    //     if is_dark_mode { "Active" } else { "Inactive" }
    // );
    // let theme_item_title = NSString::from_str(&theme_state);
    // theme_item.setTitle(&theme_item_title);
    // unsafe { theme_item.setTarget(Some(&menu_handler)) };
    // menu.addItem(&theme_item);

    // Toggle Dark/Light Mode
    let is_dark_mode = shared_state.borrow().is_dark_mode;
    let system_auto_dark_mode = shared_state.borrow().system_auto_dark_mode;
    let toggle_item_title =
        NSString::from_str(&toggle_item_title(is_dark_mode, system_auto_dark_mode));
    let toggle_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &toggle_item_title,
            Some(sel!(toggleDarkLight:)),
            ns_string!("t"),
        );
        item.setTitle(&toggle_item_title);
        item.setTarget(Some(&menu_handler));
        item.setTag(TOGGLE_ITEM_TAG);
        item
    };
    menu.addItem(&toggle_item);

    // Configure
    let configure_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Configure"),
            Some(sel!(openConfig:)),
            ns_string!(","),
        );
        item.setTarget(Some(&delegate));
        if system_auto_dark_mode {
            item.setEnabled(false);
        }
        item
    };
    menu.addItem(&configure_item);

    // Quit
    let quit_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Quit"),
            Some(sel!(quitApp:)),
            ns_string!("q"),
        );
        item.setTarget(Some(&menu_handler));
        item
    };
    menu.addItem(&quit_item);

    // let request_location_item = unsafe {
    //     NSMenuItem::initWithTitle_action_keyEquivalent(
    //         NSMenuItem::alloc(mtm),
    //         ns_string!("Request Location"),
    //         Some(sel!(requestLocation:)),
    //         ns_string!("l"),
    //     )
    // };
    // unsafe { request_location_item.setTarget(Some(&menu_handler)) };
    // menu.addItem(&request_location_item);

    (menu, menu_handler, delegate)
}

pub fn update_menu(state: &AppState) {
    let is_dark_mode = state.is_dark_mode;
    let system_auto_dark_mode = state.system_auto_dark_mode;
    let current_schedule_type = state.schedule_type;
    if let Some(mtm) = MainThreadMarker::new() {
        let status_item = state.status_item.get().cloned();
        if let Some(status_item) = status_item {
            // Menu Bar Icon
            if let Some(button) = status_item.button(mtm) {
                let image = crate::utils::get_status_bar_icon(is_dark_mode);
                button.setImage(Some(&image));
            }

            // Next Event Item & Toggle Dark/Light Mode Item
            if let Some(main_menu) = status_item.menu(mtm) {
                for item in main_menu.itemArray() {
                    if item.tag() == NEXT_EVENT_ITEM_TAG {
                        let new_title = get_next_event_text(&state);
                        item.setTitle(&NSString::from_str(&new_title));
                    }

                    if item.tag() == TOGGLE_ITEM_TAG {
                        let new_title = toggle_item_title(is_dark_mode, system_auto_dark_mode);
                        item.setTitle(&NSString::from_str(&new_title));
                    }
                }
            }
        }
    }

    // Schedule Mode Submenu
    let submenu = state.schedule_submenu.get().cloned();
    if let Some(submenu) = submenu {
        for item in submenu.itemArray() {
            if item.isSeparatorItem() {
                continue;
            }

            let tag = item.tag() as i32;
            let new_state = if tag == current_schedule_type as i32 {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            };
            item.setState(new_state);
        }
    }
}
