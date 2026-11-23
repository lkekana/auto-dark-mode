use eframe::egui::{self, FontId, RichText};
use eframe::{self, App};
use muda::*;
use std::collections::HashMap;

struct CountApp {
    counter: i32,
    menu_ids: HashMap<String, MenuId>, // ID mapping for each menu item
    #[cfg(target_os = "macos")]
    _menu: Menu, // Keep a reference to the macOS menu object
}
impl CountApp {
    fn new(ctx: &egui::Context) -> Self {
        // Counter menu items
        let increment = MenuItem::new("Increment", true, None);
        let decrement = MenuItem::new("Decrement", true, None);
        let reset = MenuItem::new("Reset", true, None);
        // Settings menu items
        let dark_mode = MenuItem::new("Toggle Dark Mode", true, None);
        let about = MenuItem::new("About", true, None);
        let menu_ids = HashMap::from([
            ("inc".into(), increment.id().clone()),
            ("dec".into(), decrement.id().clone()),
            ("reset".into(), reset.id().clone()),
            ("dark".into(), dark_mode.id().clone()),
            ("about".into(), about.id().clone()),
        ]);
        // Create two top-level menus
        let counter_menu =
            Submenu::with_items("Counter", true, &[&increment, &decrement, &reset]).unwrap();
        let settings_menu = Submenu::with_items("Settings", true, &[&dark_mode, &about]).unwrap();
        // Add both to the main menu
        let menu = Menu::with_items(&[&counter_menu, &settings_menu]).unwrap();
        #[cfg(target_os = "macos")]
        menu.init_for_nsapp(); // attach to macOS menu bar
        ctx.request_repaint();
        Self {
            counter: 0,
            menu_ids,
            #[cfg(target_os = "macos")]
            _menu: menu,
        }
    }
    /// Receive and handle menu events
    fn handle_menu_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.menu_ids["inc"] {
                self.counter += 1;
            } else if event.id == self.menu_ids["dec"] {
                self.counter -= 1;
            } else if event.id == self.menu_ids["reset"] {
                self.counter = 0;
            } else {
                continue;
            }
            ctx.request_repaint(); // Request repaint when the counter changes
        }
    }
}
impl App for CountApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Process any incoming menu events
        self.handle_menu_events(ctx);
        // Draw the UI
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Count App");
            ui.horizontal(|ui| {
                if ui.button("Increment").clicked() {
                    self.counter += 1;
                }
                if ui.button("Decrement").clicked() {
                    self.counter -= 1;
                }
                if ui.button("Reset").clicked() {
                    self.counter = 0;
                }
            });
            ui.label(
                RichText::new(format!("Current Count: {}", self.counter))
                    .font(FontId::proportional(40.0))
                    .color(egui::Color32::WHITE),
            );
        });
    }
}
fn main() -> eframe::Result<()> {
//     println!("Hello, world!");
let options = eframe::NativeOptions {
        ..Default::default()
    };
    eframe::run_native(
        "Count App",
        options,
        Box::new(|cc| Ok(Box::new(CountApp::new(&cc.egui_ctx)))),
    )
}