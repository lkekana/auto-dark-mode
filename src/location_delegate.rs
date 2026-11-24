#![deny(unsafe_op_in_unsafe_fn)]

use crate::state::SharedState;
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_location::{
    CLAuthorizationStatus, CLLocation, CLLocationManager, CLLocationManagerDelegate,
};
use objc2_foundation::{NSArray, NSError, NSObjectProtocol};

pub struct LocationDelegateIvars {
    state: SharedState,
}

define_class!(
    // Must be initialized and run on a thread with an active RunLoop (usually main)
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = LocationDelegateIvars]
    #[name = "RustLocationDelegate"]
    pub struct LocationDelegate;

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

                    let mut state = self.ivars().state.borrow_mut();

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
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        let this = mtm
            .alloc::<LocationDelegate>()
            .set_ivars(LocationDelegateIvars { state });
        unsafe { msg_send![Self::alloc(mtm), init] }
    }

    pub fn handle_authorization_change(&self, status: CLAuthorizationStatus) {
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
