#![deny(unsafe_op_in_unsafe_fn)]
use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSAutoresizingMaskOptions,
    NSBackingStoreType, NSColor, NSFont, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSTextAlignment,
    NSTextField, NSVariableStatusItemLength, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_core_location::{
    CLAuthorizationStatus, CLLocation, CLLocationManager, CLLocationManagerDelegate,
};
use objc2_foundation::{
    NSArray, NSData, NSDate, NSError, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSRunLoop, NSSize, ns_string,
};

#[derive(Debug, Default)]
struct AppDelegateIvars {
    window: OnceCell<Retained<NSWindow>>,
}

define_class!(
    // SAFETY:
    // - The superclass NSObject does not have any subclassing requirements.
    // - `Delegate` does not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppDelegateIvars]
    struct Delegate;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: `NSApplicationDelegate` has no safety requirements.
    unsafe impl NSApplicationDelegate for Delegate {
        // SAFETY: The signature is correct.
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, notification: &NSNotification) {
            let mtm = self.mtm();

            let app = unsafe { notification.object() }
                .unwrap()
                .downcast::<NSApplication>()
                .unwrap();

            let text_field = unsafe {
                let text_field = NSTextField::labelWithString(ns_string!("Hello, World!"), mtm);
                text_field.setFrame(NSRect::new(
                    NSPoint::new(5.0, 100.0),
                    NSSize::new(290.0, 100.0),
                ));
                text_field.setTextColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
                    0.0, 0.5, 0.0, 1.0,
                )));
                text_field.setAlignment(NSTextAlignment::Center);
                text_field.setFont(Some(&NSFont::systemFontOfSize(45.0)));
                text_field.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                text_field
            };

            // SAFETY: We disable releasing when closed below.
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 300.0)),
                    NSWindowStyleMask::Titled
                        | NSWindowStyleMask::Closable
                        | NSWindowStyleMask::Miniaturizable
                        | NSWindowStyleMask::Resizable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            // SAFETY: Disable auto-release when closing windows.
            // This is required when creating `NSWindow` outside a window
            // controller.
            unsafe { window.setReleasedWhenClosed(false) };

            // Set various window properties.
            window.setTitle(ns_string!("A window"));
            let view = window.contentView().expect("window must have content view");
            unsafe { view.addSubview(&text_field) };
            window.center();
            unsafe { window.setContentMinSize(NSSize::new(300.0, 300.0)) };
            window.setDelegate(Some(ProtocolObject::from_ref(self)));

            // Show the window.
            window.makeKeyAndOrderFront(None);

            // Store the window in the delegate.
            self.ivars().window.set(window).unwrap();

            app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

            // Activate the application.
            // Required when launching unbundled (as is done with Cargo).
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
        }
    }

    // SAFETY: `NSWindowDelegate` has no safety requirements.
    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            // Quit the application when the window is closed.
            unsafe { NSApplication::sharedApplication(self.mtm()).terminate(None) };
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppDelegateIvars::default());
        // SAFETY: The signature of `NSObject`'s `init` method is correct.
        unsafe { msg_send![super(this), init] }
    }
}

// Define an Objective-C target class to handle menu item clicks
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct MenuHandler;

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
            unsafe {
                let manager = CLLocationManager::new();
                let delegate = LocationDelegate::new(mtm);

                // Assign delegate (note: CLLocationManager holds a weak reference, so keep `delegate` alive)
                let proto = ProtocolObject::from_ref(&*delegate);
                manager.setDelegate(Some(proto));

                // Request permission and begin updates
                manager.requestWhenInUseAuthorization();
                manager.startUpdatingLocation();
            }
        }
    }
);

impl MenuHandler {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // Must be initialized and run on a thread with an active RunLoop (usually main)
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustLocationDelegate"]
    struct LocationDelegate;

    unsafe impl NSObjectProtocol for LocationDelegate {}

    unsafe impl CLLocationManagerDelegate for LocationDelegate {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn did_update_locations(
            &self,
            manager: &CLLocationManager,
            locations: &NSArray<CLLocation>,
        ) {
            if let Some(location) = locations.lastObject() {
                unsafe {
                    let coord = location.coordinate();
                    println!(
                        "Latitude: {}, Longitude: {}",
                        coord.latitude, coord.longitude
                    );

                    // Stop updates if you only need a single reading
                    manager.stopUpdatingLocation();
                }
            }
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn did_fail_with_error(&self, _manager: &CLLocationManager, error: &NSError) {
            eprintln!("Location error: {:?}", error);
        }

        // #[unsafe(method(locationManager:didChangeAuthorizationStatus::))]
        // fn did_change_authorization(&self, manager: &CLLocationManager) {
        //     unsafe {
        //         // Start requesting location once authorized
        //         manager.startUpdatingLocation();
        //     }
        // }
        #[unsafe(method(locationManager:didChangeAuthorizationStatus:))]
        fn did_change_authorization_status(
            &self,
            manager: &CLLocationManager,
            status: CLAuthorizationStatus,
        ) {
            unsafe {
                // Start requesting location once authorized
                manager.startUpdatingLocation();
            }
            self.handle_authorization_change(status);
        }
    }
);

impl LocationDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        unsafe { msg_send![Self::alloc(mtm), init] }
    }

    fn handle_authorization_change(&self, status: CLAuthorizationStatus) {
        match status {
            CLAuthorizationStatus::NotDetermined => {
                println!("Location permission not determined yet.");
            }
            CLAuthorizationStatus::Restricted | CLAuthorizationStatus::Denied => {
                println!("Location permission denied or restricted.");
            }
            CLAuthorizationStatus::AuthorizedAlways => {
                println!("Location permission granted.");
            }
            CLAuthorizationStatus::AuthorizedWhenInUse => {
                println!("Location permission granted for when in use.");
            }

            _ => {}
        }
    }
}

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
    let handler = MenuHandler::new(mtm);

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
        let delegate = LocationDelegate::new(mtm);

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

    app.run();
}
