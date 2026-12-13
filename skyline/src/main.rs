mod config;
mod ui;
mod weather;

use gtk4::{glib, prelude::*};

fn main() -> glib::ExitCode {
    let cfg = config::Config::load();
    let app = gtk4::Application::builder()
        .application_id("dev.skyline.widget")
        .build();
    app.connect_activate(move |app| ui::build(app, cfg.clone()));
    app.run()
}
