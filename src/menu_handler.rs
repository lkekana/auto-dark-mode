#![deny(unsafe_op_in_unsafe_fn)]

use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, NSObject};
use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send, 
};
use objc2_app_kit::
    NSApplication 
;
use objc2_core_location::
    CLLocationManager
;
use objc2_foundation::
    NSObjectProtocol 
;
use crate::location_delegate::LocationDelegate;

// Define an Objective-C target class to handle menu item clicks
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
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
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}