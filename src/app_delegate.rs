#![deny(unsafe_op_in_unsafe_fn)]
use crate::event_handlers::simple_refresh;
use crate::launch_agent;
use crate::state::{AppState, ScheduleType, SharedState};
use block2::RcBlock;
use chrono::{DateTime, Local, Timelike};
use log::{debug, error, info};
use objc2::DeclaredClass;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor,
    NSDatePicker, NSDatePickerElementFlags, NSFont, NSPopUpButton, NSTextAlignment, NSTextField,
    NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_app_kit::{NSControlStateValueOff, NSControlStateValueOn};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidWakeNotification,
    NSWorkspaceSessionDidBecomeActiveNotification,
};
use objc2_foundation::{
    NSCalendar, NSDateComponents, NSDistributedNotificationCenter, NSInteger, NSNotification,
    NSNotificationCenter, NSObjectProtocol, NSOperationQueue, NSPoint, NSRect, NSSize, NSString,
    ns_string,
};
use objc2_foundation::{
    NSCalendarDayChangedNotification, NSSystemClockDidChangeNotification,
    NSSystemTimeZoneDidChangeNotification, NSTimeZone,
};
use std::cell::{OnceCell, RefCell};
use std::ptr::NonNull;

const WINDOW_WIDTH: f64 = 320.0;
const WINDOW_HEIGHT: f64 = 235.0;
const LABEL_X: f64 = 20.0;
const INPUT_X: f64 = 125.0;
const INPUT_WIDTH: f64 = 180.0;
const BUTTON_Y: f64 = 5.0;
const MODE_ROW_Y: f64 = 195.0;
const START_ROW_Y: f64 = 120.0;
const END_ROW_Y: f64 = 85.0;
const BUTTON_WIDTH: f64 = 120.0;

#[derive(Debug, Default)]
pub struct AppDelegateIvars {
    pub window: RefCell<Option<Retained<NSWindow>>>,
    pub state: SharedState,
    nc_observers: OnceCell<[Retained<ProtocolObject<dyn NSObjectProtocol>>; 3]>,
    nc_shared_observers: OnceCell<[Retained<ProtocolObject<dyn NSObjectProtocol>>; 4]>,
}

define_class!(
    // SAFETY:
    // - The superclass NSObject does not have any subclassing requirements.
    // - `Delegate` does not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[name = "ADMAppDelegate"]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppDelegateIvars]
    pub struct Delegate;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            println!("App finished launching");
            info!("App finished launching");
            let ivars = self.ivars();

            let nc = NSNotificationCenter::defaultCenter();
            let nc_shared = NSWorkspace::sharedWorkspace().notificationCenter();
            let dnc = NSDistributedNotificationCenter::defaultCenter();
            let main_queue = NSOperationQueue::mainQueue();

            let state_display_wake = ivars.state.clone();
            let display_wake_observer_block = RcBlock::new(move |notification: NonNull<NSNotification>| {
                let _notif = unsafe { notification.as_ref() };
                debug!("SYSTEM EVENT - NSWorkspaceScreensDidWakeNotification: Display did wake: {:?}", _notif);
                println!("Display did wake!");
                simple_refresh(&state_display_wake);
            });

            let state_sys_wake = ivars.state.clone();
            let sys_wake_observer_block = RcBlock::new(move |notification: NonNull<NSNotification>| {
                let _notif = unsafe { notification.as_ref() };
                debug!("SYSTEM EVENT - NSWorkspaceDidWakeNotification: System did wake: {:?}", _notif);
                println!("System did wake!");
                simple_refresh(&state_sys_wake);
            });

            let state_tz = ivars.state.clone();
            let tz_observer_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
                    NSTimeZone::resetSystemTimeZone();
                    let tz = NSTimeZone::systemTimeZone();
                    debug!("SYSTEM EVENT - NSSystemTimeZoneDidChangeNotification: Time zone changed to: {:?}", tz.name());
                    println!("System time zone changed to: {:?}", tz.name());
                    simple_refresh(&state_tz);
            });

            let state_sys_time = ivars.state.clone();
            let sys_time_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
                debug!("SYSTEM EVENT - NSSystemClockDidChangeNotification: System clock changed");
                println!("System clock changed!");
                simple_refresh(&state_sys_time);
            });

            let state_day_changed = ivars.state.clone();
            let day_changed_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
                debug!("SYSTEM EVENT - NSCalendarDayChangedNotification: Calendar day changed");
                println!("Day changed!");
                simple_refresh(&state_day_changed);
            });

            let state_user_active = ivars.state.clone();
            let user_active_block = RcBlock::new(move |_notif: NonNull<NSNotification>| {
                debug!("SYSTEM EVENT - NSWorkspaceSessionDidBecomeActiveNotification: User session became active");
                println!("User session became active!");
                simple_refresh(&state_user_active);
            });

            let state_theme = ivars.state.clone();
            let theme_observer_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
                debug!("SYSTEM EVENT - AppleInterfaceThemeChangedNotification: System appearance changed");
                println!("System appearance changed!");
                simple_refresh(&state_theme);
            });

            let tz_observer = unsafe {
                nc.addObserverForName_object_queue_usingBlock(
                    Some(NSSystemTimeZoneDidChangeNotification),
                    None,
                    Some(&main_queue),
                    &tz_observer_block,
                )
            };

            let display_wake_observer = unsafe {
                nc_shared.addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceScreensDidWakeNotification),
                    None,
                    Some(&main_queue),
                    &display_wake_observer_block,
                )
            };

            let sys_wake_observer = unsafe {
                nc_shared.addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceDidWakeNotification),
                    None,
                    Some(&main_queue),
                    &sys_wake_observer_block,
                )
            };

            let sys_time_observer = unsafe {
                nc.addObserverForName_object_queue_usingBlock(
                    Some(NSSystemClockDidChangeNotification),
                    None,
                    Some(&main_queue),
                    &sys_time_block,
                )
            };

            let day_changed_observer = unsafe {
                nc.addObserverForName_object_queue_usingBlock(
                    Some(NSCalendarDayChangedNotification),
                    None,
                    Some(&main_queue),
                    &day_changed_block,
                )
            };

            let user_active_observer = unsafe {
                nc_shared.addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceSessionDidBecomeActiveNotification),
                    None,
                    Some(&main_queue),
                    &user_active_block,
                )
            };

            let theme_observer = unsafe {
                dnc.addObserverForName_object_queue_usingBlock(
                    Some(ns_string!("AppleInterfaceThemeChangedNotification")),
                    None,
                    Some(&main_queue),
                    &theme_observer_block,
                )
            };

            let _ = self.ivars().nc_observers.set([tz_observer, sys_time_observer, day_changed_observer]);
            let _ = self.ivars().nc_shared_observers.set([display_wake_observer, sys_wake_observer, user_active_observer, theme_observer]);

            // when working on the configure menu
            // self.open_configure(sel!(openConfig:), None);
        }
    }

    // SAFETY: `NSApplicationDelegate` has no safety requirements.
    impl Delegate {
        // SAFETY: The signature is correct.
        #[unsafe(method(openConfig:))]
        fn open_configure(&self, _sender: Option<&NSObject>) {
            let ivars = self.ivars();

            // If window already exists, just bring it to front
            if let Some(existing_window) = ivars.window.borrow().as_ref() {
                update_config_window_state(&ivars.state.borrow());
                existing_window.makeKeyAndOrderFront(None);
                return;
            }

            let mtm = self.mtm();

            // let app = { notification.object() }
            //     .unwrap()
            //     .downcast::<NSApplication>()
            //     .unwrap();
            let app = NSApplication::sharedApplication(mtm);

            // let text_field = {
            //     let text_field = NSTextField::labelWithString(ns_string!("Hello, World!"), mtm);
            //     text_field.setFrame(NSRect::new(
            //         NSPoint::new(5.0, 100.0),
            //         NSSize::new(290.0, 100.0),
            //     ));
            //     text_field.setTextColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            //         0.0, 0.5, 0.0, 1.0,
            //     )));
            //     text_field.setAlignment(NSTextAlignment::Center);
            //     text_field.setFont(Some(&NSFont::systemFontOfSize(45.0)));
            //     text_field.setAutoresizingMask(
            //         NSAutoresizingMaskOptions::ViewWidthSizable
            //             | NSAutoresizingMaskOptions::ViewHeightSizable,
            //     );
            //     text_field
            // };

            // SAFETY: We disable releasing when closed below.
            // Create Window
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WINDOW_WIDTH, WINDOW_HEIGHT)),
                    NSWindowStyleMask::Titled
                        | NSWindowStyleMask::Closable
                        | NSWindowStyleMask::Miniaturizable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            window.setDelegate(Some(ProtocolObject::from_ref(self)));            // SAFETY: Disable auto-release when closing windows.
            // This is required when creating `NSWindow` outside a window
            // controller.
            unsafe { window.setReleasedWhenClosed(false) };

            // Set various window properties.
            window.setTitle(ns_string!("Configure"));
            window.center();
            window.setContentMinSize(NSSize::new(WINDOW_WIDTH, WINDOW_HEIGHT));

            let view = window.contentView().expect("window must have content view");

            // Schedule Type
            let schedule_label = NSTextField::labelWithString(ns_string!("Schedule Type:"), mtm);
            schedule_label.setFrame(NSRect::new(NSPoint::new(LABEL_X - 5.0, MODE_ROW_Y + 4.0), NSSize::new(120.0, 20.0)));
            view.addSubview(&schedule_label);

            let popup = NSPopUpButton::initWithFrame_pullsDown(
                    NSPopUpButton::alloc(mtm),
                    NSRect::new(NSPoint::new(INPUT_X, MODE_ROW_Y), NSSize::new(INPUT_WIDTH, 25.0)),
                    false,
                )
            ;
            popup.addItemWithTitle(ns_string!("Sunset to Sunrise"));
            popup.addItemWithTitle(ns_string!("Sync with Night Shift"));
            popup.addItemWithTitle(ns_string!("Custom Schedule"));
            let system_auto_dark_mode = ivars.state.borrow().system_auto_dark_mode;
            if system_auto_dark_mode {
                popup.addItemWithTitle(ns_string!("Disabled (System Overrides)"));
            }
            else {
                popup.addItemWithTitle(ns_string!("Disabled"));
            }

            let schedule_type = ivars.state.borrow().schedule_type;
            let current_idx = match schedule_type {
                ScheduleType::SunsetSunrise => 0,
                ScheduleType::NightShiftSync => 1,
                ScheduleType::CustomSchedule => 2,
                ScheduleType::Disabled => 3,
            };
            unsafe {
                if system_auto_dark_mode {
                    popup.setEnabled(false);
                }
                popup.selectItemAtIndex(current_idx);
                popup.setTarget(Some(self));
                popup.setAction(Some(sel!(scheduleTypeChanged:)));
                view.addSubview(&popup);
            }

            let custom_schedule_label = NSTextField::labelWithString(ns_string!("Custom Schedule"), mtm);
            custom_schedule_label.setFrame(NSRect::new(NSPoint::new(LABEL_X, START_ROW_Y + 32.0), NSSize::new(120.0, 20.0)));
            view.addSubview(&custom_schedule_label);

            let main_box = NSBox::initWithFrame(NSBox::alloc(mtm), NSRect::new(NSPoint::new(LABEL_X - 10.0, END_ROW_Y - 15.0), NSSize::new(WINDOW_WIDTH - 20.0, 110.0)))
            ;
            main_box.setBoxType(NSBoxType::Custom);
            main_box.setBorderColor(&NSColor::colorWithSRGBRed_green_blue_alpha(0.8, 0.8, 0.8, 1.0));
            main_box.setBorderWidth(1.0);

            view.addSubview(&main_box);


            // Custom Schedule Start Time
            let custom_schedule_start_label = NSTextField::labelWithString(ns_string!("Start Time:"), mtm);
            custom_schedule_start_label.setFrame(NSRect::new(NSPoint::new(LABEL_X, START_ROW_Y), NSSize::new(120.0, 20.0)));
            view.addSubview(&custom_schedule_start_label);

            let start_picker = NSDatePicker::initWithFrame(
                    NSDatePicker::alloc(mtm),
                    NSRect::new(NSPoint::new(INPUT_X, START_ROW_Y), NSSize::new(INPUT_WIDTH, 25.0)),
                )
            ;
            start_picker.setDatePickerElements(NSDatePickerElementFlags::HourMinute);
            view.addSubview(&start_picker);

            // Custom Schedule End Time
            let custom_schedule_end_label = NSTextField::labelWithString(ns_string!("End Time:"), mtm);
            custom_schedule_end_label.setFrame(NSRect::new(NSPoint::new(LABEL_X, END_ROW_Y), NSSize::new(120.0, 20.0)));
            view.addSubview(&custom_schedule_end_label);

            let end_picker = NSDatePicker::initWithFrame(
                    NSDatePicker::alloc(mtm),
                    NSRect::new(NSPoint::new(INPUT_X, END_ROW_Y), NSSize::new(INPUT_WIDTH, 25.0)),
                )
            ;
            end_picker.setDatePickerElements(NSDatePickerElementFlags::HourMinute);
            view.addSubview(&end_picker);

            // Initialize DatePickers with current custom schedule or defaults
            let cal = NSCalendar::currentCalendar();
            let custom_schedule = ivars.state.borrow().custom_schedule;
            if let Some(custom) = custom_schedule {
                let comps = NSDateComponents::new();
                comps.setHour(custom.start_hour as NSInteger);
                comps.setMinute(custom.start_minute as NSInteger);
                if let Some(date) = cal.dateFromComponents(&comps) {
                    start_picker.setDateValue(&date);
                }

                let comps_end = NSDateComponents::new();
                comps_end.setHour(custom.end_hour as NSInteger);
                comps_end.setMinute(custom.end_minute as NSInteger);
                if let Some(date) = cal.dateFromComponents(&comps_end) {
                    end_picker.setDateValue(&date);
                }
            } else {
                let comps = NSDateComponents::new();
                comps.setHour(20);
                comps.setMinute(0);
                if let Some(date) = cal.dateFromComponents(&comps) {
                    start_picker.setDateValue(&date);
                }

                let comps_end = NSDateComponents::new();
                comps_end.setHour(8);
                comps_end.setMinute(0);
                if let Some(date) = cal.dateFromComponents(&comps_end) {
                    end_picker.setDateValue(&date);
                }
            }

            let is_custom = schedule_type == ScheduleType::CustomSchedule;
            start_picker.setEnabled(is_custom);
            end_picker.setEnabled(is_custom);

            let title = ns_string!("Start app at login");

            // Creates a standard macOS checkbox with an attached clickable label
            let checkbox = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    title,
                    Some(self),
                    Some(sel!(onCheckboxToggled:)),
                    mtm,
                )
            };

            // Set frame (or disable translatesAutoresizingMaskIntoConstraints for Auto Layout)
            checkbox.setFrame(NSRect::new(
                NSPoint::new(20.0, 40.0),
                NSSize::new(200.0, 24.0),
            ));

            // Set initial state (Checked / Unchecked)
            let start_at_login = launch_agent::is_enabled();
            checkbox.setState(if start_at_login {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            view.addSubview(&checkbox);

            // Save and Cancel Buttons
            let save_btn = unsafe {
                NSButton::buttonWithTitle_target_action(
                    ns_string!("Save"),
                    Some(self),
                    Some(sel!(saveConfigClicked:)),
                    mtm,
                )
            };
            save_btn.setFrame(NSRect::new(NSPoint::new(170.0, BUTTON_Y), NSSize::new(BUTTON_WIDTH, 30.0)));
            save_btn.setKeyEquivalent(ns_string!("\r")); // Enter key
            view.addSubview(&save_btn);

            let cancel_btn = unsafe {
                NSButton::buttonWithTitle_target_action(
                    ns_string!("Cancel"),
                    Some(self),
                    Some(sel!(cancelConfigClicked:)),
                    mtm,
                )
            };
            cancel_btn.setFrame(NSRect::new(NSPoint::new(25.0, BUTTON_Y), NSSize::new(BUTTON_WIDTH, 30.0)));
            cancel_btn.setKeyEquivalent(ns_string!("\x1b")); // Escape key
            view.addSubview(&cancel_btn);

            // Store in state
            ivars.state.borrow_mut().popup = Some(popup.clone());
            ivars.state.borrow_mut().start_picker = Some(start_picker.clone());
            ivars.state.borrow_mut().end_picker = Some(end_picker.clone());
            ivars.state.borrow_mut().open_at_login_checkbox = Some(checkbox.clone());

            // Show the window.
            window.makeKeyAndOrderFront(None);

            // Store the window in the delegate.
            // self.ivars().window.set(window).unwrap();

            // app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

            *ivars.window.borrow_mut() = Some(window);

            // Activate the application.
            // Required when launching unbundled (as is done with Cargo).
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);

            // std::mem::forget(window);
        }

        #[unsafe(method(scheduleTypeChanged:))]
        fn schedule_type_changed(&self, _sender: Option<&NSObject>) {
            let ivars = self.ivars();
            let (popup, start_picker, end_picker) = {
                let state_borrow = ivars.state.borrow();
                (
                    state_borrow.popup.clone(),
                    state_borrow.start_picker.clone(),
                    state_borrow.end_picker.clone(),
                )
            };
            if let Some(popup) = popup {
                let idx = popup.indexOfSelectedItem();
                let is_custom = idx == 2;
                if let Some(start) = start_picker {
                    start.setEnabled(is_custom);
                }
                if let Some(end) = end_picker {
                    end.setEnabled(is_custom);
                }
            }
        }

        #[unsafe(method(saveConfigClicked:))]
        fn save_config_clicked(&self, _sender: Option<&NSObject>) {
            info!("Save button clicked. Saving configuration...");
            let ivars = self.ivars();

            let (popup, mut schedule_type, start_picker, end_picker, open_at_login_checkbox) = {
                let state = ivars.state.borrow();
                (
                    state.popup.clone(),
                    state.schedule_type,
                    state.start_picker.clone(),
                    state.end_picker.clone(),
                    state.open_at_login_checkbox.clone()
                )
            };
            if let Some(popup) = popup {
                ivars.state.borrow_mut().last_used_schedule_type = schedule_type;
                let idx = popup.indexOfSelectedItem();
                schedule_type = match idx {
                    0 => ScheduleType::SunsetSunrise,
                    1 => ScheduleType::NightShiftSync,
                    2 => ScheduleType::CustomSchedule,
                    3 => ScheduleType::Disabled,
                    _ => ScheduleType::SunsetSunrise,
                };
                ivars.state.borrow_mut().schedule_type = schedule_type;
            }

            {

            if schedule_type == ScheduleType::CustomSchedule {
                if let (Some(start), Some(end)) = (start_picker, end_picker) {
                    let mtm = self.mtm();
                    info!("Saving custom schedule: start={:?}, end={:?}", start.dateValue(), end.dateValue());
                    println!("Start time: {:?}", start.dateValue());
                    let start_dt: DateTime<Local> = {
                        let start_utc = crate::utils::nsdate_to_utc(Some(start.dateValue() ));
                        if let Some(dt) = start_utc {
                            dt.with_timezone(&Local)
                        } else {
                            show_error_alert(mtm, "Invalid Start Time", "The selected start time is invalid. Please select a valid time.");
                            return;
                        }
                    };
                    println!("Start time (Local): {:?}", start_dt);
                    println!("End time: {:?}", end.dateValue());
                    let end_dt: DateTime<Local> = {
                        let end_utc = crate::utils::nsdate_to_utc(Some(end.dateValue() ));
                        if let Some(dt) = end_utc {
                            dt.with_timezone(&Local)
                        } else {
                            show_error_alert(mtm, "Invalid End Time", "The selected end time is invalid. Please select a valid time.");
                            return;
                        }
                    };
                    info!("New custom schedule (local): start={:?}, end={:?}", start_dt, end_dt);
                    println!("End time (Local): {:?}", end_dt);

                    ivars.state.borrow_mut().custom_schedule = Some(crate::config::CustomSchedule {
                        start_hour: start_dt.hour() as u8,
                        start_minute: start_dt.minute() as u8,
                        end_hour: end_dt.hour() as u8,
                        end_minute: end_dt.minute() as u8,
                    });
                }
            }
            }

            let open_at_login = launch_agent::is_enabled();
            let open_at_login_checked =
            if let Some(checkbox) = open_at_login_checkbox {
                checkbox.state() == NSControlStateValueOn
            } else {
                false
            };
            if open_at_login != open_at_login_checked {
                if open_at_login_checked {
                    info!("Enabling launch agent (open at login)");
                    if let Err(e) = launch_agent::enable() {
                        error!("Failed to enable launch agent: {:?}", e);
                        show_error_alert(self.mtm(), "Error", &format!("Failed to enable launch agent: {:?}", e));
                    }
                } else {
                    info!("Disabling launch agent (open at login)");
                    if let Err(e) = launch_agent::disable() {
                        error!("Failed to disable launch agent: {:?}", e);
                        show_error_alert(self.mtm(), "Error", &format!("Failed to disable launch agent: {:?}", e));
                    }
                }
            }

            {
                let state = ivars.state.borrow().clone();
                crate::config::save_config(&state);
                crate::menu_builder::update_menu(&state);
            }

            let win = ivars.window.borrow().clone();
            if let Some(win) = win { win.close(); }
        }

        #[unsafe(method(cancelConfigClicked:))]
        fn cancel_config_clicked(&self, _sender: Option<&NSObject>) {
            let ivars = self.ivars();
            let win = ivars.window.borrow().clone();
            if let Some(win) = win { win.close(); }
        }

        #[unsafe(method(onCheckboxToggled:))]
        fn on_checkbox_toggled(&self, sender: &NSButton) {
            let checked = sender.state() == NSControlStateValueOn;
            info!("Checkbox toggled: {}", if checked { "Checked" } else { "Unchecked" });
        }
    }

    // SAFETY: `NSWindowDelegate` has no safety requirements.
    unsafe impl NSWindowDelegate for Delegate {
        // #[unsafe(method(windowWillClose:))]
        // fn window_will_close(&self, _notification: &NSNotification) {
        //     // Quit the application when the window is closed.
        //     unsafe { NSApplication::sharedApplication(self.mtm()).terminate(None) };
        // }

        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            // Clear the stored window and controls so they are recreated next time
            let ivars = self.ivars();
            *ivars.window.borrow_mut() = None;
            let mut state = ivars.state.borrow_mut();
            state.popup = None;
            state.start_picker = None;
            state.end_picker = None;
        }
    }
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        // let this = Self::alloc(mtm).set_ivars(AppDelegateIvars::default());
        // let this = mtm.alloc().set_ivars(AppDelegateIvars { state });
        let this = mtm.alloc().set_ivars(AppDelegateIvars {
            window: RefCell::new(None),
            state,
            nc_observers: OnceCell::new(),
            nc_shared_observers: OnceCell::new(),
        });

        // SAFETY: The signature of `NSObject`'s `init` method is correct.
        unsafe { msg_send![super(this), init] }
    }
}

pub fn update_config_window_state(state: &AppState) {
    if let Some(popup) = state.popup.clone() {
        let current_idx = match state.schedule_type {
            ScheduleType::SunsetSunrise => 0,
            ScheduleType::NightShiftSync => 1,
            ScheduleType::CustomSchedule => 2,
            ScheduleType::Disabled => 3,
        };
        if state.system_auto_dark_mode {
            popup.setEnabled(false);
        } else {
            popup.setEnabled(true);
        }
        popup.selectItemAtIndex(current_idx);
    }

    if let (Some(start), Some(end)) = (state.start_picker.clone(), state.end_picker.clone()) {
        let is_custom = state.schedule_type == ScheduleType::CustomSchedule;
        start.setEnabled(is_custom);
        end.setEnabled(is_custom);

        let cal = NSCalendar::currentCalendar();
        if let Some(custom) = state.custom_schedule {
            let comps = NSDateComponents::new();
            comps.setHour(custom.start_hour as NSInteger);
            comps.setMinute(custom.start_minute as NSInteger);
            if let Some(date) = cal.dateFromComponents(&comps) {
                start.setDateValue(&date);
            }

            let comps_end = NSDateComponents::new();
            comps_end.setHour(custom.end_hour as NSInteger);
            comps_end.setMinute(custom.end_minute as NSInteger);
            if let Some(date) = cal.dateFromComponents(&comps_end) {
                end.setDateValue(&date);
            }
        } else {
            let comps = NSDateComponents::new();
            comps.setHour(20);
            comps.setMinute(0);
            if let Some(date) = cal.dateFromComponents(&comps) {
                start.setDateValue(&date);
            }

            let comps_end = NSDateComponents::new();
            comps_end.setHour(8);
            comps_end.setMinute(0);
            if let Some(date) = cal.dateFromComponents(&comps_end) {
                end.setDateValue(&date);
            }
        }
    }
}

pub fn show_error_alert(mtm: MainThreadMarker, title: &str, message: &str) {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Critical);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    alert.addButtonWithTitle(ns_string!("OK"));

    // Displays the modal alert and blocks until dismissed
    alert.runModal();
}
