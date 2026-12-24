#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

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

    if let Some(mins) = cli.slideshow {
        config.settings.slideshow_minutes = mins;
        config.save();
        platform::sync_slideshow_timer(mins);
        if mins == 0 {
            println!("Setwall slideshow disabled.");
        } else {
            println!("Setwall slideshow enabled: every {mins} minutes.");
        }
        return;
    }

    let wallpaper_dir = config.resolve_wallpaper_dir(&cli);
    let entries = scan_wallpapers(
        &wallpaper_dir,
        config.settings.max_wallpapers,
        config.settings.deduplicate,
    );

    if cli.random {
        if let Some(entry) = pick_random_entry(&entries) {
            if cli.filename {
                println!("{}", entry.filename);
            } else {
                println!("{}", entry.path.display());
            }
            if !cli.print_only {
                platform::apply_wallpaper_sync(
                    &entry.path,
                    platform::ApplyMode::AllDesktops,
                    config.settings.fit_mode,
                );
                theme::sync_theme_async(entry.path.clone(), config.theme_sync.clone());
            }
        }
        return;
    }

    let event_loop = EventLoop::new().expect("create winit event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = SetwallApp::new(config, cli, wallpaper_dir, entries);
    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("[ERROR] Event loop failed: {err}");
        std::process::exit(1);
    }
}

fn pick_random_entry(entries: &[scanner::WallpaperEntry]) -> Option<&scanner::WallpaperEntry> {
    if entries.is_empty() {
        return None;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    entries.get(nanos % entries.len())
}
