use crate::config::CustomSchedule;
use crate::event_handlers::simple_refresh;
use crate::night_shift::NightShiftSchedule;
use crate::state::{AppState, ScheduleType, SharedState};
use chrono::{Duration, Local, NaiveTime, Timelike, Utc};
use log::info;
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_foundation::{NSObject, NSTimer};

const DEFAULT_POLL_INTERVAL: f64 = 60.0; // 60s
const DISABLED_POLL_INTERVAL: f64 = 300.0; // 5 minutes

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ADMScheduleTimerTarget"]
    #[thread_kind = MainThreadOnly]
    #[ivars = SharedState]
    pub struct TimerTarget;

    unsafe impl NSObjectProtocol for TimerTarget {}

    impl TimerTarget {
        #[unsafe(method(timerFired:))]
        fn timer_fired(&self, _timer: &NSTimer) {
            let state = self.ivars().clone();
            state.borrow_mut().schedule_paused_until = None; // unpause
            simple_refresh(&state);
        }
    }
);

impl TimerTarget {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(state);
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ADMPollTarget"]
    #[thread_kind = MainThreadOnly]
    #[ivars = SharedState]
    pub struct PollTarget;

    unsafe impl NSObjectProtocol for PollTarget {}

    impl PollTarget {
        #[unsafe(method(pollFired:))]
        fn poll_fired(&self, _timer: &NSTimer) {
            info!("Poll timer fired, refreshing state...");
            let state = self.ivars().clone();
            simple_refresh(&state);
        }
    }
);

impl PollTarget {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(state);
        unsafe { msg_send![super(this), init] }
    }
}

pub fn next_event_from_schedule(
    event: Option<chrono::DateTime<Utc>>,
    next_event: Option<chrono::DateTime<Utc>>,
) -> Option<chrono::DateTime<Utc>> {
    let now = Utc::now();
    match (event, next_event) {
        (Some(e), Some(ne)) => {
            if e > now {
                Some(e)
            } else if ne > now {
                Some(ne)
            } else {
                None
            }
        }
        (Some(e), None) => {
            if e > now {
                Some(e)
            } else {
                None
            }
        }
        (None, Some(ne)) => {
            if ne > now {
                Some(ne)
            } else {
                None
            }
        }
        (None, None) => None,
    }
}

pub fn get_next_event_time(state: &AppState) -> Option<chrono::DateTime<Utc>> {
    match state.schedule_type {
        ScheduleType::Disabled => None,
        ScheduleType::SunsetSunrise => {
            let schedule = state.latest_brightness_schedule.as_ref()?;
            info!("Next event time (Sunset/Sunrise): {:?}", schedule);
            if state.is_daytime {
                next_event_from_schedule(schedule.sunset, schedule.next_sunset)
            } else {
                next_event_from_schedule(schedule.sunrise, schedule.next_sunrise)
            }
        }
        ScheduleType::NightShiftSync => {
            let schedule = state.latest_brightness_schedule.as_ref()?;
            let info = state.night_shift_info.as_ref()?;
            if info.schedule_is_off {
                return None;
            }
            match info.schedule {
                NightShiftSchedule::SunsetToSunrise => {
                    if state.is_daytime {
                        next_event_from_schedule(schedule.sunset, schedule.next_sunset)
                    } else {
                        next_event_from_schedule(schedule.sunrise, schedule.next_sunrise)
                    }
                }
                NightShiftSchedule::Custom { from, to } => {
                    let custom = CustomSchedule {
                        start_hour: from.0 as u8,
                        start_minute: from.1 as u8,
                        end_hour: to.0 as u8,
                        end_minute: to.1 as u8,
                    };
                    next_custom_schedule_time(&custom, Local::now())
                }
                _ => None,
            }
        }
        ScheduleType::CustomSchedule => {
            let custom = state.custom_schedule?;
            next_custom_schedule_time(&custom, Local::now())
        }
    }
}

pub fn next_custom_schedule_time(
    custom: &CustomSchedule,
    now: chrono::DateTime<Local>,
) -> Option<chrono::DateTime<Utc>> {
    let start_time =
        NaiveTime::from_hms_opt(custom.start_hour as u32, custom.start_minute as u32, 0)?;
    let end_time = NaiveTime::from_hms_opt(custom.end_hour as u32, custom.end_minute as u32, 0)?;

    let mut candidates = vec![];
    for day_offset in 0..2 {
        let date = now.date_naive() + Duration::days(day_offset);
        if let Some(dt) = date.and_hms_opt(start_time.hour(), start_time.minute(), 0) {
            // .and_local_timezone(Local).earliest() returns the earliest valid local time (handles DST transitions)
            if let Some(local_dt) = dt.and_local_timezone(Local).earliest() {
                candidates.push(local_dt.with_timezone(&Utc));
            }
        }
        if let Some(dt) = date.and_hms_opt(end_time.hour(), end_time.minute(), 0) {
            if let Some(local_dt) = dt.and_local_timezone(Local).earliest() {
                candidates.push(local_dt.with_timezone(&Utc));
            }
        }
    }

    let now_utc = now.with_timezone(&Utc);
    candidates.into_iter().filter(|&dt| dt > now_utc).min()
}

pub fn schedule_next_event(state: &SharedState, mtm: MainThreadMarker) {
    let mut state_mut = state.borrow_mut();

    if let Some(timer) = state_mut.schedule_timer.take() {
        timer.invalidate();
    }

    let next_dt = get_next_event_time(&state_mut);
    if let Some(next_dt) = next_dt {
        info!("Next event time: {}", next_dt);
        let now = Utc::now();
        let interval = (next_dt - now).num_seconds().max(1) as f64;

        let target = state_mut
            .schedule_timer_target
            .get_or_init(|| TimerTarget::new(mtm, state.clone()));
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                interval,
                target,
                sel!(timerFired:),
                None,
                false,
            )
        };
        state_mut.schedule_timer = Some(timer);
        info!("Scheduled next event timer for {} seconds", interval);
    }
}

pub fn setup_poll_timer(state: &SharedState, mtm: MainThreadMarker) {
    let mut state_mut = state.borrow_mut();
    if let Some(timer) = state_mut.poll_timer.take() {
        timer.invalidate();
    }

    let interval = if state_mut.schedule_type == ScheduleType::Disabled {
        info!("Using 5m poll interval for Disabled schedule");
        DISABLED_POLL_INTERVAL
    } else {
        info!("Using 60s poll interval for active schedule");
        DEFAULT_POLL_INTERVAL
    };

    let target = state_mut
        .poll_target
        .get_or_init(|| PollTarget::new(mtm, state.clone()));
    let timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            interval,
            target,
            sel!(pollFired:),
            None,
            true,
        )
    };
    timer.setTolerance(0.1 * interval); // use a tolerance of 10% of the interval (6 seconds) to improve power efficiency
    state_mut.poll_timer = Some(timer);
    if state_mut.schedule_type == ScheduleType::Disabled {
        info!("Started 5m Disabled poll timer");
    } else {
        info!("Started 60s poll timer");
    }
}

pub fn poll_interval_still_correct(state: &AppState) -> bool {
    let expected_interval = if state.schedule_type == ScheduleType::Disabled {
        DISABLED_POLL_INTERVAL
    } else {
        DEFAULT_POLL_INTERVAL
    };

    if let Some(timer) = &state.poll_timer {
        let current_interval = timer.timeInterval();
        (current_interval - expected_interval).abs() < f64::EPSILON
    } else {
        false
    }
}

pub fn in_window(search_time: chrono::DateTime<Local>, from: (u8, u8), to: (u8, u8)) -> bool {
    let start_time = NaiveTime::from_hms_opt(from.0 as u32, from.1 as u32, 0).unwrap();
    let end_time = NaiveTime::from_hms_opt(to.0 as u32, to.1 as u32, 0).unwrap();

    let search_time_naive = search_time.time();

    if start_time <= end_time {
        // Normal case: the window does not cross midnight
        search_time_naive >= start_time && search_time_naive < end_time
    } else {
        // Window crosses midnight
        search_time_naive >= start_time || search_time_naive < end_time
    }
}
