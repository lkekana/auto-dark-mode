use crate::app_delegate::update_config_window_state;
use crate::appearance::toggle_dark_light_mode;
use crate::menu_builder::update_menu;
use crate::night_shift::NightShiftSchedule;
use crate::scheduler::{in_window, poll_interval_still_correct, setup_poll_timer};
use crate::state::{AppState, ScheduleType, SharedState, update_state_from_system_values};
use chrono::{Local, Timelike};
use log::debug;
use objc2::MainThreadMarker;
use std::time::Instant;

pub fn theme_update_needed(state: &AppState) -> bool {
    let is_dark_mode = state.is_dark_mode;
    let is_daytime = state.is_daytime;

    match state.schedule_type {
        ScheduleType::Disabled => false,
        ScheduleType::SunsetSunrise => is_daytime && is_dark_mode || !is_daytime && !is_dark_mode,
        // ScheduleType::NightShiftSync => {
        //     if let Some(night_shift_info) = &state.night_shift_info {
        //         night_shift_info.is_active != is_dark_mode
        //     } else {
        //         false
        //     }
        // }
        // match NightShift schedule, instead of NightShift state
        // ScheduleType::NightShiftSync => is_daytime && is_dark_mode || !is_daytime && !is_dark_mode,
        ScheduleType::NightShiftSync => {
            let Some(info) = state.night_shift_info else {
                return false;
            };
            if info.schedule_is_off {
                return false;
            }
            let should_be_dark = match info.schedule {
                NightShiftSchedule::SunsetToSunrise => !state.is_daytime,
                NightShiftSchedule::Custom { from, to } => in_window(
                    Local::now(),
                    (from.0 as u8, from.1 as u8),
                    (to.0 as u8, to.1 as u8),
                ),
                _ => return false,
            };
            should_be_dark != state.is_dark_mode
        }
        ScheduleType::CustomSchedule => {
            if let Some(custom_schedule) = &state.custom_schedule {
                let now = Local::now();
                let now_mins = now.hour() * 60 + now.minute();
                let start_mins =
                    custom_schedule.start_hour as u32 * 60 + custom_schedule.start_minute as u32;
                let end_mins =
                    custom_schedule.end_hour as u32 * 60 + custom_schedule.end_minute as u32;

                let should_be_dark_mode = if start_mins <= end_mins {
                    now_mins >= start_mins && now_mins < end_mins
                } else {
                    now_mins >= start_mins || now_mins < end_mins
                };
                return should_be_dark_mode && !is_dark_mode
                    || !should_be_dark_mode && is_dark_mode;
            } else {
                false
            }
        }
    }
}

pub fn simple_refresh(state: &SharedState) {
    let start = Instant::now();
    // update state
    update_state_from_system_values(state);

    // change theme if necessary (will also update state)
    let should_update_theme: bool = {
        let state = state.borrow();
        if state.system_auto_dark_mode {
            debug!("System auto dark mode is enabled, skipping theme update.");
            false
        } else if state.schedule_type == ScheduleType::Disabled {
            debug!("Schedule is disabled, skipping theme update.");
            false
        } else if let Some(dt) = state.schedule_paused_until {
            debug!(
                "Schedule is manually paused until {}, skipping theme update.",
                dt
            );
            false
        } else {
            theme_update_needed(&state)
        }
    };
    if should_update_theme {
        toggle_dark_light_mode(state);
    }

    // ensure poll timer is still correct
    {
        let current_state = state.borrow().clone();
        if let Some(ref poll_timer) = current_state.poll_timer {
            if !poll_interval_still_correct(&current_state) {
                poll_timer.invalidate();
                state.borrow_mut().poll_timer = None;
                let mtm = MainThreadMarker::new().unwrap();
                setup_poll_timer(state, mtm);
            }
        }
    }

    let latest_state = state.borrow().clone();

    // schedule next exact timer
    if let Some(mtm) = MainThreadMarker::new() {
        crate::scheduler::schedule_next_event(state, mtm);
    }

    // update UI
    update_config_window_state(&latest_state);
    update_menu(&latest_state);

    let runtime = start.elapsed();
    log::debug!("Poll refresh completed in {:?}", runtime);
}
