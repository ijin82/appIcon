mod config;
mod desktop;
mod i18n;
mod icons;
mod ui;

use std::env;

use adw::prelude::*;

pub const APP_ID: &str = "io.github.appicon";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    if env::args().any(|arg| arg == "--version" || arg == "-V") {
        println!("appicon v{APP_VERSION}");
        return;
    }

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .build();

    app.connect_activate(|app| {
        ui::build_ui(app);
    });

    app.run();
}
