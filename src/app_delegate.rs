#![deny(unsafe_op_in_unsafe_fn)]
use crate::state::{ScheduleType, SharedState};
use std::cell::RefCell;

use chrono::{DateTime, Local, Timelike};
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor,
    NSControlStateValueOff, NSControlStateValueOn, NSDatePicker, NSDatePickerElementFlags, NSFont,
    NSPopUpButton, NSTextAlignment, NSTextField, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    NSCalendar, NSCalendarUnit, NSDate, NSDateComponents, NSInteger, NSNotification,
    NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
};

const WINDOW_WIDTH: f64 = 320.0;
const WINDOW_HEIGHT: f64 = 210.0;
const LABEL_X: f64 = 20.0;
const INPUT_X: f64 = 125.0;
const INPUT_WIDTH: f64 = 180.0;
const BUTTON_Y: f64 = 5.0;
const MODE_ROW_Y: f64 = 170.0;
const START_ROW_Y: f64 = 95.0;
const END_ROW_Y: f64 = 60.0;
const BUTTON_WIDTH: f64 = 120.0;

#[derive(Debug, Default)]
pub struct AppDelegateIvars {
    pub window: RefCell<Option<Retained<NSWindow>>>,
    pub state: SharedState,
    pub popup: RefCell<Option<Retained<NSPopUpButton>>>,
    pub start_picker: RefCell<Option<Retained<NSDatePicker>>>,
    pub end_picker: RefCell<Option<Retained<NSDatePicker>>>,
}

define_class!(
    // SAFETY:
    // - The superclass NSObject does not have any subclassing requirements.
    // - `Delegate` does not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppDelegateIvars]
    pub struct Delegate;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            println!("App finished launching");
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
                // update components with current state before showing
                if let Some(popup) = ivars.popup.borrow().as_ref() {
                    let state_borrow = ivars.state.borrow();
                    let current_idx = match state_borrow.schedule_type {
                        ScheduleType::SunsetSunrise => 0,
                        ScheduleType::NightShiftSync => 1,
                        ScheduleType::CustomSchedule => 2,
                        ScheduleType::Disabled => 3,
                    };
                    unsafe {
                        if state_borrow.system_auto_dark_mode {
                            popup.setEnabled(false);
                        } else {
                            popup.setEnabled(true);
                        }
                        popup.selectItemAtIndex(current_idx);
                    }
                }

                if let (Some(start), Some(end)) = (ivars.start_picker.borrow().as_ref(), ivars.end_picker.borrow().as_ref()) {
                    let state_borrow = ivars.state.borrow();
                    let is_custom = state_borrow.schedule_type == ScheduleType::CustomSchedule;
                    start.setEnabled(is_custom);
                    end.setEnabled(is_custom);

                    let cal = NSCalendar::currentCalendar();
                    if let Some(custom) = state_borrow.custom_schedule {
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
            // SAFETY: Disable auto-release when closing windows.
            // This is required when creating `NSWindow` outside a window
            // controller.
            unsafe { window.setReleasedWhenClosed(false) };

            // Set various window properties.
            window.setTitle(ns_string!("Configure"));
            window.center();
            window.setContentMinSize(NSSize::new(WINDOW_WIDTH, WINDOW_HEIGHT));

            let view = window.contentView().expect("window must have content view");
            let state_borrow = ivars.state.borrow();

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
            if state_borrow.system_auto_dark_mode {
                popup.addItemWithTitle(ns_string!("Disabled (System Overrides)"));
            }
            else {
                popup.addItemWithTitle(ns_string!("Disabled"));
            }

            let current_idx = match state_borrow.schedule_type {
                ScheduleType::SunsetSunrise => 0,
                ScheduleType::NightShiftSync => 1,
                ScheduleType::CustomSchedule => 2,
                ScheduleType::Disabled => 3,
            };
            unsafe {
                if state_borrow.system_auto_dark_mode {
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
            // 12 = NSHourMinuteDatePickerElementFlag (4 for Hour + 8 for Minute)
            start_picker.setDatePickerElements(NSDatePickerElementFlags::from_bits_truncate(12));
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
            end_picker.setDatePickerElements(NSDatePickerElementFlags::from_bits_truncate(12));
            view.addSubview(&end_picker);

            // Initialize DatePickers with current custom schedule or defaults
            let cal = NSCalendar::currentCalendar();
            if let Some(custom) = state_borrow.custom_schedule {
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

            let is_custom = state_borrow.schedule_type == ScheduleType::CustomSchedule;
            start_picker.setEnabled(is_custom);
            end_picker.setEnabled(is_custom);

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

            // Store in ivars
            *ivars.popup.borrow_mut() = Some(popup);
            *ivars.start_picker.borrow_mut() = Some(start_picker);
            *ivars.end_picker.borrow_mut() = Some(end_picker);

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
            if let Some(popup) = ivars.popup.borrow().as_ref() {
                let idx = popup.indexOfSelectedItem();
                let is_custom = idx == 2;
                if let Some(start) = ivars.start_picker.borrow().as_ref() {
                    start.setEnabled(is_custom);
                }
                if let Some(end) = ivars.end_picker.borrow().as_ref() {
                    end.setEnabled(is_custom);
                }
            }
        }

        #[unsafe(method(saveConfigClicked:))]
        fn save_config_clicked(&self, _sender: Option<&NSObject>) {
            let ivars = self.ivars();
            let mut state = ivars.state.borrow_mut();

            if let Some(popup) = ivars.popup.borrow().as_ref() {
                let idx = popup.indexOfSelectedItem();
                state.schedule_type = match idx {
                    0 => ScheduleType::SunsetSunrise,
                    1 => ScheduleType::NightShiftSync,
                    2 => ScheduleType::CustomSchedule,
                    3 => ScheduleType::Disabled,
                    _ => ScheduleType::SunsetSunrise,
                };
            }

            if state.schedule_type == ScheduleType::CustomSchedule {
                if let (Some(start), Some(end)) = (ivars.start_picker.borrow().as_ref(), ivars.end_picker.borrow().as_ref()) {
                    let mtm = self.mtm();
                    let cal = NSCalendar::currentCalendar();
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
                    println!("End time (Local): {:?}", end_dt);

                    state.custom_schedule = Some(crate::config::CustomSchedule {
                        start_hour: start_dt.hour() as u8,
                        start_minute: start_dt.minute() as u8,
                        end_hour: end_dt.hour() as u8,
                        end_minute: end_dt.minute() as u8,
                    });
                }
            }

            crate::config::save_config(&state);
            crate::menu_builder::update_menu(&state);

            if let Some(win) = ivars.window.borrow().as_ref() {
                win.close();
            }
        }

        #[unsafe(method(cancelConfigClicked:))]
        fn cancel_config_clicked(&self, _sender: Option<&NSObject>) {
            let ivars = self.ivars();
            if let Some(win) = ivars.window.borrow().as_ref() {
                win.close();
            }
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
            *ivars.popup.borrow_mut() = None;
            *ivars.start_picker.borrow_mut() = None;
            *ivars.end_picker.borrow_mut() = None;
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
            popup: RefCell::new(None),
            start_picker: RefCell::new(None),
            end_picker: RefCell::new(None),
        });

        // SAFETY: The signature of `NSObject`'s `init` method is correct.
        unsafe { msg_send![super(this), init] }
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
