#![deny(unsafe_op_in_unsafe_fn)]
use crate::state::SharedState;
use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSAutoresizingMaskOptions,
    NSBackingStoreType, NSColor, NSFont, NSTextAlignment, NSTextField, NSWindow, NSWindowDelegate,
    NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObjectProtocol, NSPoint, NSRect, NSSize, ns_string};

#[derive(Debug, Default)]
pub struct AppDelegateIvars {
    pub window: OnceCell<Retained<NSWindow>>,
    pub state: SharedState,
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
            let mtm = self.mtm();

            // let app = { notification.object() }
            //     .unwrap()
            //     .downcast::<NSApplication>()
            //     .unwrap();
            let app = NSApplication::sharedApplication(mtm);

            let text_field = {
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
            window.setTitle(ns_string!("Configure"));
            let view = window.contentView().expect("window must have content view");
            view.addSubview(&text_field);
            window.center();
            window.setContentMinSize(NSSize::new(300.0, 300.0));
            window.setDelegate(Some(ProtocolObject::from_ref(self)));

            // Show the window.
            window.makeKeyAndOrderFront(None);

            // Store the window in the delegate.
            self.ivars().window.set(window).unwrap();

            // app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

            // Activate the application.
            // Required when launching unbundled (as is done with Cargo).
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);

            // std::mem::forget(window);
        }
    }

    // SAFETY: `NSWindowDelegate` has no safety requirements.
    unsafe impl NSWindowDelegate for Delegate {
        // #[unsafe(method(windowWillClose:))]
        // fn window_will_close(&self, _notification: &NSNotification) {
        //     // Quit the application when the window is closed.
        //     unsafe { NSApplication::sharedApplication(self.mtm()).terminate(None) };
        // }
    }
);

impl Delegate {
    pub fn new(mtm: MainThreadMarker, state: SharedState) -> Retained<Self> {
        // let this = Self::alloc(mtm).set_ivars(AppDelegateIvars::default());
        // let this = mtm.alloc().set_ivars(AppDelegateIvars { state });
        let this = mtm.alloc().set_ivars(AppDelegateIvars {
            window: OnceCell::new(),
            state,
        });

        // SAFETY: The signature of `NSObject`'s `init` method is correct.
        unsafe { msg_send![super(this), init] }
    }
}
