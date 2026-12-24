mod app;
mod cache;
mod cli;
mod config;
mod decoder;
mod layout;
mod platform;
mod render;
mod scanner;
mod theme;

use app::SetwallApp;
use clap::Parser;
use cli::Cli;
use config::Config;
use scanner::scan_wallpapers;
use winit::event_loop::{ControlFlow, EventLoop};

fn main() {
    let cli = Cli::parse();
    let mut config = Config::load_or_create();
    config.apply_cli(&cli);

    let wallpaper_dir = config.resolve_wallpaper_dir(&cli);
    let entries = scan_wallpapers(
        &wallpaper_dir,
        config.settings.max_wallpapers,
        config.settings.deduplicate,
    );

    let event_loop = EventLoop::new().expect("create winit event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = SetwallApp::new(config, cli, wallpaper_dir, entries);
    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("[ERROR] Event loop failed: {err}");
        std::process::exit(1);
    }
}
