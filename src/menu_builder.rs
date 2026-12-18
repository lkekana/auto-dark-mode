use crate::app_delegate::Delegate;
use crate::config::CustomSchedule;
use crate::launch_agent;
use crate::menu_handler::MenuHandler;
use crate::night_shift::NightShiftSchedule;
use crate::scheduler::{next_custom_schedule_time, next_event_from_schedule};
use crate::state::{AppState, ScheduleType, SharedState};
use chrono::Local;
use chrono::Timelike;
use log::{debug, error, info, warn};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuItem};
use objc2_foundation::{NSString, ns_string};
use std::fmt::format;

pub const NEXT_EVENT_ITEM_TAG: isize = 9999;
pub const THEME_TOGGLE_ITEM_ITAG: isize = 9998;
pub const PAUSE_TOGGLE_ITEM_ITAG: isize = 9997;
pub const OPEN_AT_LOGIN_ITEM_ITAG: isize = 9996;

pub fn get_next_event_text(state: &AppState) -> String {
    match state.schedule_type {
        ScheduleType::Disabled => {
            if state.system_auto_dark_mode {
                "Schedule Disabled: System Appearance is Auto".to_string()
            } else {
                "Schedule Disabled".to_string()
            }
        }

        ScheduleType::NightShiftSync => {
            if let (Some(night_shift_info), Some(schedule)) = (
                state.night_shift_info,
                state.latest_brightness_schedule.clone(),
            ) {
                if !night_shift_info.schedule_is_off
                    || night_shift_info.schedule == NightShiftSchedule::Off
                {
                    "Schedule Disabled: Night Shift is Off".to_string()
                } else {
                    match night_shift_info.schedule {
                        NightShiftSchedule::SunsetToSunrise => {
                            let (next_time, event_name) = if state.is_daytime {
                                let next =
                                    next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                                (next, "Sunset")
                            } else {
                                let next = next_event_from_schedule(
                                    schedule.sunrise,
                                    schedule.next_sunrise,
                                );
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
                            let custom = CustomSchedule {
                                start_hour: from.0 as u8,
                                start_minute: from.1 as u8,
                                end_hour: to.0 as u8,
                                end_minute: to.1 as u8,
                            };
                            let next_event = next_custom_schedule_time(&custom, Local::now());
                            let time_str = next_event
                                .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                                .unwrap_or_else(|| "Unknown".to_string());
                            format!(
                                "{} Mode at {} (Custom Schedule)",
                                if state.is_dark_mode { "Light" } else { "Dark" },
                                time_str
                            )
                        }
                        _ => "Night Shift Sync: Unknown Schedule".to_string(),
                    }
                }
            } else {
                "Night Shift Sync: System Schedule Unavailable".to_string()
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
            if let Some(schedule) = state.latest_brightness_schedule.as_ref() {
                let (next_time, event_name) = if state.is_daytime {
                    let next = next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                    (next, "Sunset")
                } else {
                    let next = next_event_from_schedule(schedule.sunrise, schedule.next_sunrise);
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
            } else {
                "Sunset/Sunrise: System Schedule Unavailable".to_string()
            }
        } // _ => "Unknown Schedule Type".to_string(),
    }
}

pub fn theme_toggle_item_title(is_dark_mode: bool, system_auto_dark_mode: bool) -> String {
    format!(
        "Swap to {} Mode{}",
        if is_dark_mode { "Light" } else { "Dark" },
        if system_auto_dark_mode {
            " (Override System Auto Mode)"
        } else {
            ""
        }
    )
}

pub fn pause_toggle_item_title(state: &AppState) -> String {
    let (_, next_event_name) = match state.schedule_type {
        ScheduleType::Disabled => (
            "forever (disabled)".to_string(),
            "forever (disabled)".to_string(),
        ),
        ScheduleType::SunsetSunrise => {
            if let Some(schedule) = state.latest_brightness_schedule.clone() {
                let (next_time, event_name) = if state.is_daytime {
                    let next = next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                    (next, "Sunset")
                } else {
                    let next = next_event_from_schedule(schedule.sunrise, schedule.next_sunrise);
                    (next, "Sunrise")
                };

                let time_str = next_time
                    .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                    .unwrap_or_else(|| "Unknown".to_string());

                (
                    format!("Until Next {} at {}", event_name, time_str),
                    event_name.to_string(),
                )
            } else {
                (
                    "Until Next Sunset/Sunrise (Schedule Unavailable)".to_string(),
                    "Next Solar Event".to_string(),
                )
            }
        }
        ScheduleType::NightShiftSync => {
            if let (Some(night_shift_info), Some(schedule)) = (
                state.night_shift_info,
                state.latest_brightness_schedule.clone(),
            ) {
                if night_shift_info.schedule_is_off {
                    (
                        "Until Night Shift is Enabled".to_string(),
                        "Night Shift is Enabled".to_string(),
                    )
                } else {
                    match night_shift_info.schedule {
                        NightShiftSchedule::SunsetToSunrise => {
                            let (next_time, event_name) = if state.is_daytime {
                                let next =
                                    next_event_from_schedule(schedule.sunset, schedule.next_sunset);
                                (next, "Sunset")
                            } else {
                                let next = next_event_from_schedule(
                                    schedule.sunrise,
                                    schedule.next_sunrise,
                                );
                                (next, "Sunrise")
                            };

                            let time_str = next_time
                                .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                                .unwrap_or_else(|| "Unknown".to_string());

                            (
                                format!("Until Next {} at {}", event_name, time_str),
                                event_name.to_string(),
                            )
                        }
                        NightShiftSchedule::Custom { from, to } => {
                            let custom = CustomSchedule {
                                start_hour: from.0 as u8,
                                start_minute: from.1 as u8,
                                end_hour: to.0 as u8,
                                end_minute: to.1 as u8,
                            };
                            let next_event = next_custom_schedule_time(&custom, Local::now());
                            let time_str = next_event
                                .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                                .unwrap_or_else(|| "Unknown".to_string());
                            (format!("Until {}", time_str), time_str)
                        }
                        _ => (
                            "Until Next Night Shift Event (Unknown Schedule)".to_string(),
                            "Next Night Shift Event".to_string(),
                        ),
                    }
                }
            } else {
                (
                    "Until Next Night Shift Event (Info Unavailable)".to_string(),
                    "Next Night Shift Event".to_string(),
                )
            }
        }
        // ScheduleType::CustomSchedule => "Next Custom Schedule Event".to_string(),
        ScheduleType::CustomSchedule => {
            if let Some(custom) = &state.custom_schedule {
                let next_event = next_custom_schedule_time(custom, Local::now());
                let time_str = next_event
                    .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
                    .unwrap_or_else(|| "Unknown".to_string());
                (format!("Until {}", time_str), time_str.into())
            } else {
                (
                    "Until Next Custom Schedule Event (Schedule Unavailable)".to_string(),
                    "--:--".to_string(),
                )
            }
        } // _ => (
          //     "Until Next Event (Unknown Schedule Type)".to_string(),
          //     "--:--".to_string(),
          // ),
    };
    match state.schedule_paused_until {
        Some(_) => format!("Paused until {}", next_event_name),
        None => format!("Pause until {}", next_event_name),
    }
}

pub fn build_menu(
    mtm: MainThreadMarker,
    shared_state: &SharedState,
    delegate: Retained<Delegate>,
) -> (Retained<NSMenu>, Retained<MenuHandler>, Retained<Delegate>) {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    let menu_handler = MenuHandler::new(mtm, shared_state.clone());

    // Next Event Item (disabled, shows next event time)
    let next_event_item = NSMenuItem::new(mtm);
    next_event_item.setEnabled(false);
    next_event_item.setTag(NEXT_EVENT_ITEM_TAG);
    let next_event_text = get_next_event_text(&shared_state.borrow());
    next_event_item.setTitle(&NSString::from_str(&next_event_text));
    menu.addItem(&next_event_item);

    // Separator
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    // Schedule Mode Submenu
    let schedule_submenu = NSMenu::new(mtm);
    schedule_submenu.setAutoenablesItems(false);
    shared_state
        .borrow()
        .schedule_submenu
        .set(schedule_submenu.clone())
        .unwrap_or_else(|_| panic!("Failed to set schedule_submenu"));

    // Submenu item title item
    let mode_setter_item = NSMenuItem::new(mtm);
    mode_setter_item.setTitle(ns_string!("Schedule Mode"));
    mode_setter_item.setSubmenu(Some(&schedule_submenu));
    menu.addItem(&mode_setter_item);

    let current_schedule_type = shared_state.borrow().schedule_type;
    let night_shift_info = shared_state.borrow().night_shift_info;
    let system_auto_dark_mode = shared_state.borrow().system_auto_dark_mode;

    let sunset_sunrise_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Dark Mode at Sunset"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        item.setTag(ScheduleType::SunsetSunrise as isize);
        item
    };
    schedule_submenu.addItem(&sunset_sunrise_mode_toggle);

    let night_shift_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Sync with Night Shift"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        let mut night_shift_schedule_enabled = true;
        if let Some(info) = &night_shift_info {
            if info.schedule_is_off {
                debug!("Night Shift schedule_is_off: {}", info.schedule_is_off);
                // println!("Night Shift schedule_is_off: {}", info.schedule_is_off);
                info!(
                    "Night Shift Sync menu item is disabled due to Night Shift being off or system auto dark mode being enabled"
                );
                night_shift_schedule_enabled = false;
            }
        } else {
            info!("Night Shift info is unavailable, disabling Night Shift Sync menu item");
            night_shift_schedule_enabled = false;
        }

        item.setTag(ScheduleType::NightShiftSync as isize);
        if !night_shift_schedule_enabled {
            item.setEnabled(false);
        }
        item
    };
    schedule_submenu.addItem(&night_shift_mode_toggle);

    let custom_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Custom Schedule"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        item.setTag(ScheduleType::CustomSchedule as isize);
        item
    };
    schedule_submenu.addItem(&custom_mode_toggle);

    let disabled_mode_toggle = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Disable"),
            Some(sel!(toggleScheduleMode:)),
            ns_string!(""),
        );
        item.setTag(ScheduleType::Disabled as isize);
        item
    };
    schedule_submenu.addItem(&disabled_mode_toggle);

    for item in schedule_submenu.itemArray() {
        unsafe { item.setTarget(Some(&menu_handler)) };
        if system_auto_dark_mode {
            item.setEnabled(false);
        }
        let tag: isize = item.tag();
        if ScheduleType::try_from(tag).is_err() {
            warn!("Invalid Schedule Type submenu item with tag: {}", tag);
        }
        item.setState(NSControlStateValueOff);
    }
    if let Some(current_schedule_item) =
        schedule_submenu.itemWithTag(current_schedule_type as isize)
    {
        current_schedule_item.setState(NSControlStateValueOn);
    } else {
        warn!(
            "Failed to find Schedule Type submenu item with tag: {}",
            current_schedule_type as isize
        );
    }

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

    // Manual Adjustments Submenu
    let manual_submenu = NSMenu::new(mtm);
    manual_submenu.setAutoenablesItems(false);
    shared_state
        .borrow()
        .manual_submenu
        .set(manual_submenu.clone())
        .unwrap_or_else(|_| panic!("Failed to set manual_submenu"));

    // Submenu item title item
    let manual_menu_item = NSMenuItem::new(mtm);
    manual_menu_item.setTitle(ns_string!("Manual"));
    manual_menu_item.setSubmenu(Some(&manual_submenu));
    menu.addItem(&manual_menu_item);

    // Toggle Dark/Light Mode
    let is_dark_mode = shared_state.borrow().is_dark_mode;
    let system_auto_dark_mode = shared_state.borrow().system_auto_dark_mode;
    let theme_toggle_item_title = NSString::from_str(&theme_toggle_item_title(
        is_dark_mode,
        system_auto_dark_mode,
    ));
    let theme_toggle_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &theme_toggle_item_title,
            Some(sel!(toggleDarkLight:)),
            ns_string!("t"),
        );
        item.setTitle(&theme_toggle_item_title);
        item.setTarget(Some(&menu_handler));
        item.setTag(THEME_TOGGLE_ITEM_ITAG);
        item
    };
    manual_submenu.addItem(&theme_toggle_item);

    // Pause until next event
    let schedule_paused_until = shared_state.borrow().schedule_paused_until;
    let pause_toggle_item_title =
        NSString::from_str(&pause_toggle_item_title(&shared_state.borrow()));
    let pause_toggle_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &pause_toggle_item_title,
            Some(sel!(togglePause:)),
            ns_string!("P"),
        );
        item.setEnabled(!system_auto_dark_mode && current_schedule_type != ScheduleType::Disabled);
        item.setState(match schedule_paused_until {
            Some(_) => NSControlStateValueOn,
            None => NSControlStateValueOff,
        });
        item.setTitle(&pause_toggle_item_title);
        item.setTarget(Some(&menu_handler));
        item.setTag(PAUSE_TOGGLE_ITEM_ITAG);
        item
    };
    manual_submenu.addItem(&pause_toggle_item);

    // Separator
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    // Open at Login
    let launch_agent_enabled = if launch_agent::is_enabled() {
        info!("Launch agent is enabled");

        // run this to update the .plist with the current executable path
        let enable_result = launch_agent::enable();
        if enable_result.is_err() {
            warn!(
                "Failed to re-enable launch agent: {:?}",
                enable_result.err()
            );
        }
        true
    } else {
        info!("Launch agent is disabled");
        false
    };
    let open_at_login_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Open at Login"),
            Some(sel!(toggleOpenAtLogin:)),
            ns_string!(""),
        );
        item.setEnabled(true);
        item.setState(match launch_agent_enabled {
            true => NSControlStateValueOn,
            false => NSControlStateValueOff,
        });
        item.setTitle(ns_string!("Open at Login"));
        item.setTarget(Some(&menu_handler));
        item.setTag(OPEN_AT_LOGIN_ITEM_ITAG);
        item
    };
    menu.addItem(&open_at_login_item);

    // Configure
    let configure_item = unsafe {
        let item = NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            ns_string!("Configure"),
            Some(sel!(openConfig:)),
            ns_string!(","),
        );
        item.setTarget(Some(&delegate));
        // if system_auto_dark_mode {
        //     item.setEnabled(false);
        // }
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
        item.setEnabled(true);
        item.setTarget(Some(&menu_handler));
        item
    };
    menu.addItem(&quit_item);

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
                // for item in main_menu.itemArray() {
                //     if item.tag() == NEXT_EVENT_ITEM_TAG {
                //         let new_title = get_next_event_text(state);
                //         item.setTitle(&NSString::from_str(&new_title));
                //     }
                // }
                if let Some(next_event_item) = main_menu.itemWithTag(NEXT_EVENT_ITEM_TAG) {
                    let new_title = get_next_event_text(state);
                    next_event_item.setTitle(&NSString::from_str(&new_title));
                } else {
                    error!(
                        "Failed to find Next Event menu item with tag {}",
                        NEXT_EVENT_ITEM_TAG
                    );
                }
            }
        }
    }

    // Schedule Mode Submenu
    let schedule_submenu = state.schedule_submenu.get().cloned();
    if let Some(schedule_submenu) = schedule_submenu {
        for item in schedule_submenu.itemArray() {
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
            if system_auto_dark_mode && tag != ScheduleType::Disabled as i32 {
                item.setEnabled(false);
            } else {
                item.setEnabled(true);
            }
            if tag == ScheduleType::NightShiftSync as i32 {
                if let Some(info) = &state.night_shift_info {
                    if info.schedule_is_off || system_auto_dark_mode {
                        item.setEnabled(false);
                    }
                } else {
                    item.setEnabled(false);
                }
            }
        }
    }

    // Manual Adjustments Submenu
    let manual_submenu = state.manual_submenu.get().cloned();
    if let Some(manual_submenu) = manual_submenu {
        for item in manual_submenu.itemArray() {
            if item.isSeparatorItem() {
                continue;
            }

            let tag = item.tag();
            if tag == THEME_TOGGLE_ITEM_ITAG {
                let new_title = theme_toggle_item_title(is_dark_mode, system_auto_dark_mode);
                item.setTitle(&NSString::from_str(&new_title));
            }
            if tag == PAUSE_TOGGLE_ITEM_ITAG {
                let new_title = pause_toggle_item_title(state);
                item.setTitle(&NSString::from_str(&new_title));
                item.setEnabled(
                    !system_auto_dark_mode && state.schedule_type != ScheduleType::Disabled,
                );
                item.setState(match state.schedule_paused_until {
                    Some(_) => NSControlStateValueOn,
                    None => NSControlStateValueOff,
                });
            }
        }
    }
}
