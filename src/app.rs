use crate::cli::{Cli, EffectType};
use crate::config::{Config, rgba_to_linear_f32};
use crate::decoder::{DecodeResult, ImageDecoderPool};
use crate::layout::{LayoutMode, Rect, compute_max_scroll, compute_target_rect, grid_columns};
use crate::platform::{ApplyMode, apply_wallpaper_async, sync_slideshow_timer, trash_file};
use crate::render::{DrawCard, GpuRenderer, PostParams};
use crate::scanner::{WallpaperEntry, find_duplicate_files, scan_wallpapers};
use crate::theme::sync_theme_async;
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

const HELP_UI_SLOT: usize = 100;
const SEARCH_UI_SLOT: usize = 101;
const SETTINGS_BASE_SLOT: usize = 200;
const MODAL_TITLE_SLOT: usize = 300;
const MODAL_BTN_BASE_SLOT: usize = 301;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    AddPictures,
    ChooseFolder,
    Rescan,
    CycleLayout,
    ToggleSettings,
    ToggleHelp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingItem {
    Transparent,
    Deduplicate,
    FilterSmall,
    Slideshow,
    ThemeSync,
    ConfirmDelete,
    ToggleAdvancedTab,
    ChooseFolderAdv,
    CycleFitMode,
    CycleMinRes,
    ExitOnApply,
    Bloom,
    Particles,
    CleanDuplicates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModalAction {
    ConfirmDeleteOne,
    ConfirmDeleteNoAsk,
    ConfirmDeleteDupes,
    Cancel,
}

struct ModalButton {
    slot: usize,
    action: ModalAction,
    rect: Rect,
}

enum ActiveModal {
    DeleteSingle { path: PathBuf, filename: String },
    DeleteDuplicates { files: Vec<PathBuf> },
}

struct SettingRow {
    slot: usize,
    item: SettingItem,
    rect: Rect,
}

struct MenuButton {
    slot: usize,
    action: MenuAction,
    width: f32,
    rect: Rect,
}

struct CardAnim {
    rect: Rect,
    vel_x: f32,
    vel_y: f32,
    hover: f32,
    load_alpha: f32,
    valid: bool,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    size: f32,
}

pub struct SetwallApp {
    config: Config,
    cli: Cli,
    wallpaper_dir: PathBuf,
    entries: Vec<WallpaperEntry>,
    anims: Vec<CardAnim>,
    filtered: Vec<usize>,
    decoder: ImageDecoderPool,
    requested_thumbs: HashSet<usize>,

    window: Option<Arc<Window>>,
    renderer: Option<GpuRenderer>,

    layout: LayoutMode,
    apply_mode: ApplyMode,
    master_scale: f32,
    scroll_x: f32,
    scroll_y: f32,
    smooth_scroll_x: f32,
    smooth_scroll_y: f32,

    hovered_index: Option<usize>,
    hovered_button: Option<MenuAction>,
    hovered_setting: Option<SettingItem>,
    hovered_modal_btn: Option<ModalAction>,
    menu_buttons: Vec<MenuButton>,
    setting_rows: Vec<SettingRow>,
    modal_buttons: Vec<ModalButton>,
    active_modal: Option<ActiveModal>,
    settings_advanced_tab: bool,
    dock_anim: f32,
    dock_pinned: bool,
    mouse_pos: (f32, f32),
    modifiers: ModifiersState,

    is_searching: bool,
    search_query: String,
    favorites_only: bool,
    show_settings: bool,
    show_help: bool,

    preview_index: Option<usize>,
    closing_preview_index: Option<usize>,
    preview_start_rect: Rect,
    preview_anim: f32,
    preview_request_id: u64,
    preview_aspect: f32,

    particles: Vec<Particle>,
    active_effect: EffectType,
    effect_timer: f32,
    effect_duration: f32,
    is_exiting: bool,

    start_time: Instant,
    last_frame: Instant,
    needs_redraw: bool,
}

fn spawn_anims(count: usize, base_thumb: f32) -> Vec<CardAnim> {
    (0..count)
        .map(|i| {
            // Deterministic pseudo-random offscreen spawn (like original setwall.c fly-in)
            let h = (i as u32).wrapping_mul(2654435761);
            let rx = ((h & 0x3FF) as f32) - 512.0;
            let ry = 850.0 + (((h >> 10) & 0x1FF) as f32);
            CardAnim {
                rect: Rect {
                    x: rx,
                    y: ry,
                    w: base_thumb * 0.5,
                    h: base_thumb * 0.5,
                },
                vel_x: 0.0,
                vel_y: 0.0,
                hover: 0.0,
                load_alpha: 0.0,
                valid: true,
            }
        })
        .collect()
}

impl SetwallApp {
    pub fn new(
        config: Config,
        cli: Cli,
        wallpaper_dir: PathBuf,
        entries: Vec<WallpaperEntry>,
    ) -> Self {
        let (min_w, min_h) = if config.settings.filter_small_images {
            (config.settings.min_width, config.settings.min_height)
        } else {
            (0, 0)
        };
        let decoder = ImageDecoderPool::new(
            config.settings.max_threads,
            Config::cache_dir(),
            config.settings.base_thumb_size,
            min_w,
            min_h,
        );

        let anims = spawn_anims(entries.len(), config.settings.base_thumb_size as f32);
        let filtered = (0..entries.len()).collect();
        let startup = config.effects.startup_effect;

        let mut app = Self {
            config,
            cli,
            wallpaper_dir,
            entries,
            anims,
            filtered,
            decoder,
            requested_thumbs: HashSet::new(),
            window: None,
            renderer: None,
            layout: LayoutMode::Grid,
            apply_mode: ApplyMode::AllDesktops,
            master_scale: 1.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            smooth_scroll_x: 0.0,
            smooth_scroll_y: 0.0,
            hovered_index: None,
            hovered_button: None,
            hovered_setting: None,
            hovered_modal_btn: None,
            menu_buttons: Vec::new(),
            setting_rows: Vec::new(),
            modal_buttons: Vec::new(),
            active_modal: None,
            settings_advanced_tab: false,
            dock_anim: 0.0,
            dock_pinned: false,
            mouse_pos: (0.0, 200.0),
            modifiers: ModifiersState::empty(),
            is_searching: false,
            search_query: String::new(),
            favorites_only: false,
            show_settings: false,
            show_help: false,
            preview_index: None,
            closing_preview_index: None,
            preview_start_rect: Rect::default(),
            preview_anim: 0.0,
            preview_request_id: 0,
            preview_aspect: 16.0 / 9.0,
            particles: Vec::new(),
            active_effect: EffectType::None,
            effect_timer: 0.0,
            effect_duration: 0.0,
            is_exiting: false,
            start_time: Instant::now(),
            last_frame: Instant::now(),
            needs_redraw: true,
        };
        app.trigger_effect(startup, 0.75);
        app
    }

    fn trigger_effect(&mut self, effect: EffectType, duration: f32) {
        if effect == EffectType::None {
            return;
        }
        self.active_effect = effect;
        self.effect_timer = duration;
        self.effect_duration = duration;
        self.needs_redraw = true;
    }

    fn trigger_particles(&mut self, cx: f32, cy: f32) {
        if !self.config.effects.particles {
            return;
        }
        self.particles.clear();
        for i in 0..44u32 {
            let angle = (i as f32 / 44.0) * std::f32::consts::TAU + (i % 5) as f32 * 0.13;
            let speed = 180.0 + ((i.wrapping_mul(97) % 260) as f32);
            self.particles.push(Particle {
                x: cx,
                y: cy,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                life: 1.0,
                size: 5.0 + (i % 4) as f32 * 1.5,
            });
        }
        self.needs_redraw = true;
    }

    fn refresh_menu_bar(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        // Transparent label background so the glassmorphic pill shows through cleanly
        let label_bg = [0, 0, 0, 0];
        let fg = self.config.theme.text;
        let specs: [(usize, MenuAction, &str, f32); 6] = [
            (0, MenuAction::AddPictures, "+ ADD", 70.0),
            (1, MenuAction::ChooseFolder, "FOLDER", 78.0),
            (2, MenuAction::Rescan, "RESCAN", 78.0),
            (3, MenuAction::CycleLayout, self.layout.label(), 88.0),
            (4, MenuAction::ToggleSettings, "SET", 54.0),
            (5, MenuAction::ToggleHelp, "?", 34.0),
        ];

        self.menu_buttons.clear();
        for (slot, action, label, width) in specs {
            renderer.upload_ui_label(slot, label, width as u32, 26, label_bg, fg);
            self.menu_buttons.push(MenuButton {
                slot,
                action,
                width,
                rect: Rect::default(),
            });
        }

        let on_off = |b: bool| if b { "ON" } else { "OFF" };
        let slide_label = match self.config.settings.slideshow_minutes {
            0 => "SLIDESHOW: OFF".to_string(),
            m => format!("SLIDESHOW: {m}M"),
        };
        let res_label = format!(
            "MIN RES: {}X{}",
            self.config.settings.min_width, self.config.settings.min_height
        );
        let setting_specs: Vec<(SettingItem, String)> = if !self.settings_advanced_tab {
            vec![
                (
                    SettingItem::Transparent,
                    format!(
                        "TRANSPARENT BG: {}",
                        on_off(self.config.settings.transparent)
                    ),
                ),
                (
                    SettingItem::Deduplicate,
                    format!(
                        "HIDE DUPLICATES: {}",
                        on_off(self.config.settings.deduplicate)
                    ),
                ),
                (
                    SettingItem::FilterSmall,
                    format!(
                        "SKIP SMALL: {}",
                        on_off(self.config.settings.filter_small_images)
                    ),
                ),
                (SettingItem::Slideshow, slide_label),
                (
                    SettingItem::ThemeSync,
                    format!("THEME SYNC: {}", on_off(self.config.theme_sync.enabled)),
                ),
                (
                    SettingItem::ConfirmDelete,
                    format!(
                        "CONFIRM DELETE: {}",
                        on_off(self.config.settings.confirm_delete)
                    ),
                ),
                (
                    SettingItem::ToggleAdvancedTab,
                    "ADVANCED SETTINGS >>".to_string(),
                ),
            ]
        } else {
            vec![
                (
                    SettingItem::ToggleAdvancedTab,
                    "<< QUICK SETTINGS".to_string(),
                ),
                (
                    SettingItem::ChooseFolderAdv,
                    "CHANGE WALLPAPER FOLDER".to_string(),
                ),
                (
                    SettingItem::CycleFitMode,
                    format!("FIT MODE: {}", self.config.settings.fit_mode.label()),
                ),
                (SettingItem::CycleMinRes, res_label),
                (
                    SettingItem::ExitOnApply,
                    format!(
                        "EXIT ON APPLY: {}",
                        on_off(self.config.settings.exit_on_apply)
                    ),
                ),
                (
                    SettingItem::Bloom,
                    format!("HOVER BLOOM: {}", on_off(self.config.effects.bloom)),
                ),
                (
                    SettingItem::Particles,
                    format!("CLICK PARTICLES: {}", on_off(self.config.effects.particles)),
                ),
                (
                    SettingItem::CleanDuplicates,
                    "FIND & CLEAN DUPLICATES".to_string(),
                ),
            ]
        };
        self.setting_rows.clear();
        for (i, (item, text)) in setting_specs.into_iter().enumerate() {
            let slot = SETTINGS_BASE_SLOT + i;
            renderer.upload_ui_label(slot, &text, 340, 34, label_bg, fg);
            self.setting_rows.push(SettingRow {
                slot,
                item,
                rect: Rect::default(),
            });
        }

        let help_lines = [
            "SETWALL  --  KEYS & SETUP",
            "",
            "HJKL / ARROWS   MOVE & SCROLL",
            "1 2 3 4         GRID / H-RIVER / V-RIVER / WAVE",
            "/               SEARCH BY FILENAME",
            "ENTER / LMB     APPLY WALLPAPER",
            "SHIFT / RMB     FULLSCREEN PREVIEW",
            "S               APPLY RANDOM WALLPAPER",
            "F / SHIFT+F     FAVORITE / FILTER FAVORITES",
            "A / O / R       ADD IMAGES / FOLDER / RESCAN",
            "B / T / P       TINT / THEME SYNC / APPLY MODE",
            "TAB OR M        PIN TOP DOCK  (DRAG TO MOVE)",
            "Q OR ESC        QUIT / CLOSE OVERLAY",
            "",
            "DRAG & DROP IMAGES OR A FOLDER ONTO WINDOW",
            "CONFIG: ~/.CONFIG/SETWALL/CONFIG.TOML",
        ];
        renderer.upload_ui_multiline(HELP_UI_SLOT, &help_lines, 560, 384, [0, 0, 0, 0], fg);
    }

    fn refresh_search_pill(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let text = if self.is_searching {
            format!("/{}_", self.search_query)
        } else {
            format!("/{}", self.search_query)
        };
        renderer.upload_ui_label(
            SEARCH_UI_SLOT,
            &text,
            340,
            32,
            [0, 0, 0, 0],
            self.config.theme.text,
        );
    }

    fn rescan_folder(&mut self) {
        self.entries = scan_wallpapers(
            &self.wallpaper_dir,
            self.config.settings.max_wallpapers,
            self.config.settings.deduplicate,
        );
        let (min_w, min_h) = if self.config.settings.filter_small_images {
            (
                self.config.settings.min_width,
                self.config.settings.min_height,
            )
        } else {
            (0, 0)
        };
        self.decoder = ImageDecoderPool::new(
            self.config.settings.max_threads,
            Config::cache_dir(),
            self.config.settings.base_thumb_size,
            min_w,
            min_h,
        );
        self.anims = spawn_anims(
            self.entries.len(),
            self.config.settings.base_thumb_size as f32,
        );
        self.requested_thumbs.clear();
        self.hovered_index = None;
        self.preview_index = None;
        self.scroll_x = 0.0;
        self.scroll_y = 0.0;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_thumb_cache();
            renderer.clear_full_preview();
        }
        self.rebuild_filter();
        self.needs_redraw = true;
    }

    fn import_files(&mut self, files: &[PathBuf]) {
        if files.is_empty() {
            return;
        }
        let _ = std::fs::create_dir_all(&self.wallpaper_dir);
        let mut imported = 0usize;
        for src in files {
            if let Some(name) = src.file_name() {
                let mut dst = self.wallpaper_dir.join(name);
                if src == &dst {
                    continue;
                }
                // Avoid overwriting an existing wallpaper with the same filename
                if dst.exists() {
                    let stem = src
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("wallpaper");
                    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
                    for n in 1u32..1000 {
                        let candidate = if ext.is_empty() {
                            self.wallpaper_dir.join(format!("{stem}_{n}"))
                        } else {
                            self.wallpaper_dir.join(format!("{stem}_{n}.{ext}"))
                        };
                        if !candidate.exists() {
                            dst = candidate;
                            break;
                        }
                    }
                }
                if std::fs::copy(src, &dst).is_ok() {
                    imported += 1;
                }
            }
        }
        if imported > 0 {
            self.rescan_folder();
        }
    }

    fn handle_dropped_path(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.wallpaper_dir = path.clone();
            self.config.settings.default_dir = Some(path);
            self.config.save();
            self.rescan_folder();
        } else if path.is_file() {
            self.import_files(&[path]);
        }
    }

    fn handle_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::AddPictures => {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title("Add Wallpapers")
                    .add_filter("Images", &["jpg", "jpeg", "png", "webp", "heic", "heif"])
                    .pick_files()
                {
                    self.import_files(&files);
                }
            }
            MenuAction::ChooseFolder => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Choose Wallpaper Folder")
                    .set_directory(&self.wallpaper_dir)
                    .pick_folder()
                {
                    self.wallpaper_dir = dir.clone();
                    self.config.settings.default_dir = Some(dir);
                    self.config.save();
                    self.rescan_folder();
                }
            }
            MenuAction::Rescan => self.rescan_folder(),
            MenuAction::CycleLayout => {
                self.layout = self.layout.next();
                self.scroll_x = 0.0;
                self.scroll_y = 0.0;
                self.refresh_menu_bar();
                self.update_window_title();
                self.needs_redraw = true;
            }
            MenuAction::ToggleSettings => {
                self.show_settings = !self.show_settings;
                if self.active_modal.is_some() {
                    let m_hit = self
                        .modal_buttons
                        .iter()
                        .find(|b| b.rect.contains(self.mouse_pos.0, self.mouse_pos.1))
                        .map(|b| b.action);
                    if m_hit != self.hovered_modal_btn {
                        self.hovered_modal_btn = m_hit;
                        self.needs_redraw = true;
                    }
                } else if self.hovered_modal_btn.is_some() {
                    self.hovered_modal_btn = None;
                    self.needs_redraw = true;
                }

                if self.show_settings {
                    self.show_help = false;
                }
                self.needs_redraw = true;
            }
            MenuAction::ToggleHelp => {
                self.show_help = !self.show_help;
                if self.show_help {
                    self.show_settings = false;
                }
                self.needs_redraw = true;
            }
        }
    }

    fn toggle_setting(&mut self, item: SettingItem) {
        let mut needs_rescan = false;
        match item {
            SettingItem::Transparent => {
                self.config.settings.transparent = !self.config.settings.transparent;
            }
            SettingItem::Deduplicate => {
                self.config.settings.deduplicate = !self.config.settings.deduplicate;
                needs_rescan = true;
            }
            SettingItem::FilterSmall => {
                self.config.settings.filter_small_images =
                    !self.config.settings.filter_small_images;
                needs_rescan = true;
            }
            SettingItem::Slideshow => {
                self.config.settings.slideshow_minutes =
                    match self.config.settings.slideshow_minutes {
                        0 => 15,
                        15 => 30,
                        30 => 60,
                        _ => 0,
                    };
                sync_slideshow_timer(self.config.settings.slideshow_minutes);
            }
            SettingItem::ThemeSync => {
                self.config.theme_sync.enabled = !self.config.theme_sync.enabled;
            }
            SettingItem::ConfirmDelete => {
                self.config.settings.confirm_delete = !self.config.settings.confirm_delete;
            }
            SettingItem::ToggleAdvancedTab => {
                self.settings_advanced_tab = !self.settings_advanced_tab;
            }
            SettingItem::ChooseFolderAdv => {
                self.show_settings = false;
                self.handle_menu_action(MenuAction::ChooseFolder);
                return;
            }
            SettingItem::CycleFitMode => {
                self.config.settings.fit_mode = self.config.settings.fit_mode.next();
            }
            SettingItem::CycleMinRes => {
                (
                    self.config.settings.min_width,
                    self.config.settings.min_height,
                ) = match self.config.settings.min_width {
                    1280 => (1920, 1080),
                    1920 => (1024, 768),
                    _ => (1280, 720),
                };
                needs_rescan = true;
            }
            SettingItem::ExitOnApply => {
                self.config.settings.exit_on_apply = !self.config.settings.exit_on_apply;
            }
            SettingItem::Bloom => {
                self.config.effects.bloom = !self.config.effects.bloom;
            }
            SettingItem::Particles => {
                self.config.effects.particles = !self.config.effects.particles;
            }
            SettingItem::CleanDuplicates => {
                self.show_settings = false;
                self.open_duplicates_modal();
                return;
            }
        }
        self.config.save();
        self.refresh_menu_bar();
        if needs_rescan {
            self.rescan_folder();
        }
        self.needs_redraw = true;
    }

    fn delete_hovered(&mut self) {
        let Some(idx) = self.hovered_index else {
            return;
        };
        let Some(entry) = self.entries.get(idx) else {
            return;
        };
        let path = entry.path.clone();
        let filename = entry.filename.clone();

        if !self.config.settings.confirm_delete {
            if trash_file(&path) {
                self.rescan_folder();
            }
            return;
        }

        self.active_modal = Some(ActiveModal::DeleteSingle { path, filename });
        self.refresh_modal_labels();
        self.needs_redraw = true;
    }

    fn open_duplicates_modal(&mut self) {
        let files = find_duplicate_files(&self.wallpaper_dir);
        self.active_modal = Some(ActiveModal::DeleteDuplicates { files });
        self.refresh_modal_labels();
        self.needs_redraw = true;
    }

    fn refresh_modal_labels(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let fg = self.config.theme.text;
        let bg = [0, 0, 0, 0];
        self.modal_buttons.clear();

        let Some(modal) = &self.active_modal else {
            return;
        };
        match modal {
            ActiveModal::DeleteSingle { filename, .. } => {
                let short: String = filename.chars().take(28).collect();
                let title = format!("DELETE {short}?");
                renderer.upload_ui_label(MODAL_TITLE_SLOT, &title, 420, 36, bg, fg);
                let btns = [
                    (ModalAction::ConfirmDeleteOne, "DELETE (Y)"),
                    (ModalAction::ConfirmDeleteNoAsk, "DELETE & DONT ASK (A)"),
                    (ModalAction::Cancel, "CANCEL (ESC)"),
                ];
                for (i, (action, label)) in btns.into_iter().enumerate() {
                    let slot = MODAL_BTN_BASE_SLOT + i;
                    renderer.upload_ui_label(slot, label, 360, 34, bg, fg);
                    self.modal_buttons.push(ModalButton {
                        slot,
                        action,
                        rect: Rect::default(),
                    });
                }
            }
            ActiveModal::DeleteDuplicates { files } => {
                let title = if files.is_empty() {
                    "NO DUPLICATES FOUND".to_string()
                } else {
                    format!("FOUND {} DUPLICATES", files.len())
                };
                renderer.upload_ui_label(MODAL_TITLE_SLOT, &title, 420, 36, bg, fg);
                if files.is_empty() {
                    let slot = MODAL_BTN_BASE_SLOT;
                    renderer.upload_ui_label(slot, "OK (ESC)", 360, 34, bg, fg);
                    self.modal_buttons.push(ModalButton {
                        slot,
                        action: ModalAction::Cancel,
                        rect: Rect::default(),
                    });
                } else {
                    let btns = [
                        (ModalAction::ConfirmDeleteDupes, "AUTO-DELETE EXTRAS (Y)"),
                        (ModalAction::Cancel, "CANCEL (ESC)"),
                    ];
                    for (i, (action, label)) in btns.into_iter().enumerate() {
                        let slot = MODAL_BTN_BASE_SLOT + i;
                        renderer.upload_ui_label(slot, label, 360, 34, bg, fg);
                        self.modal_buttons.push(ModalButton {
                            slot,
                            action,
                            rect: Rect::default(),
                        });
                    }
                }
            }
        }
    }

    fn handle_modal_action(&mut self, action: ModalAction) {
        let modal = self.active_modal.take();
        self.hovered_modal_btn = None;
        let mut deleted_any = false;
        match (modal, action) {
            (Some(ActiveModal::DeleteSingle { path, .. }), ModalAction::ConfirmDeleteOne) => {
                deleted_any = trash_file(&path);
            }
            (Some(ActiveModal::DeleteSingle { path, .. }), ModalAction::ConfirmDeleteNoAsk) => {
                self.config.settings.confirm_delete = false;
                self.config.save();
                self.refresh_menu_bar();
                deleted_any = trash_file(&path);
            }
            (Some(ActiveModal::DeleteDuplicates { files }), ModalAction::ConfirmDeleteDupes) => {
                for p in files {
                    if trash_file(&p) {
                        deleted_any = true;
                    }
                }
            }
            _ => {}
        }
        if deleted_any {
            self.rescan_folder();
        }
        self.needs_redraw = true;
    }

    fn is_favorite(&self, entry_idx: usize) -> bool {
        self.entries
            .get(entry_idx)
            .map(|e| {
                let p = e.path.to_string_lossy();
                self.config
                    .settings
                    .favorites
                    .iter()
                    .any(|f| f == p.as_ref())
            })
            .unwrap_or(false)
    }

    fn toggle_favorite(&mut self, entry_idx: usize) {
        let Some(entry) = self.entries.get(entry_idx) else {
            return;
        };
        let path_str = entry.path.to_string_lossy().into_owned();
        if let Some(pos) = self
            .config
            .settings
            .favorites
            .iter()
            .position(|f| f == &path_str)
        {
            self.config.settings.favorites.remove(pos);
        } else {
            self.config.settings.favorites.push(path_str);
        }
        self.config.save();
        if self.favorites_only {
            self.rebuild_filter();
        }
        self.needs_redraw = true;
    }

    fn apply_random(&mut self, event_loop: &ActiveEventLoop) {
        if self.filtered.is_empty() {
            return;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        let pick = self.filtered[nanos % self.filtered.len()];
        self.hovered_index = Some(pick);
        self.apply_selected(pick, event_loop);
        self.update_window_title();
    }

    fn rebuild_filter(&mut self) {
        self.filtered.clear();
        let q = self.search_query.to_ascii_lowercase();
        for (i, entry) in self.entries.iter().enumerate() {
            if !self.anims[i].valid {
                continue;
            }
            if self.favorites_only && !self.is_favorite(i) {
                continue;
            }
            if q.is_empty() || entry.filename_lower.contains(&q) {
                self.filtered.push(i);
            }
        }
        self.update_window_title();
    }

    fn update_window_title(&self) {
        let Some(win) = &self.window else { return };
        let mut title = format!(
            "Setwall — {} | {} | {}",
            self.filtered.len(),
            self.layout.label(),
            self.apply_mode.label()
        );
        if let Some(idx) = self.hovered_index
            && let Some(entry) = self.entries.get(idx)
        {
            title.push_str(&format!(" | {}", entry.filename));
        }
        if self.is_searching || !self.search_query.is_empty() {
            title.push_str(&format!(" | /{}", self.search_query));
        }
        win.set_title(&title);
    }

    fn apply_selected(&mut self, idx: usize, event_loop: &ActiveEventLoop) {
        let Some(entry) = self.entries.get(idx) else {
            return;
        };
        let path = entry.path.clone();
        let filename = entry.filename.clone();
        let rect = self.anims[idx].rect;
        self.trigger_particles(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
        self.trigger_effect(self.config.effects.keypress_effect, 0.45);

        if self.cli.filename {
            println!("{filename}");
        } else {
            println!("{}", path.display());
        }
        let _ = std::io::stdout().flush();

        if !self.cli.print_only {
            apply_wallpaper_async(path.clone(), self.apply_mode, self.config.settings.fit_mode);
            sync_theme_async(path, self.config.theme_sync.clone());
        }

        if self.config.settings.exit_on_apply {
            self.begin_exit(event_loop);
        }
    }

    fn begin_exit(&mut self, event_loop: &ActiveEventLoop) {
        if self.config.effects.exit_effect == EffectType::None {
            event_loop.exit();
        } else {
            self.is_exiting = true;
            self.trigger_effect(self.config.effects.exit_effect, 0.35);
        }
    }

    fn open_preview(&mut self, idx: usize) {
        self.preview_index = Some(idx);
        self.closing_preview_index = Some(idx);
        self.preview_start_rect = self.anims[idx].rect;
        self.preview_request_id += 1;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_full_preview();
        }
        if let Some(entry) = self.entries.get(idx) {
            self.decoder
                .request_full(self.preview_request_id, entry.path.clone());
        }
        self.needs_redraw = true;
    }

    fn close_preview(&mut self) {
        if let Some(idx) = self.preview_index {
            self.closing_preview_index = Some(idx);
            self.preview_start_rect = self.anims[idx].rect;
        }
        self.preview_index = None;
        self.preview_request_id += 1;
        if let Some(renderer) = &mut self.renderer {
            renderer.clear_full_preview();
        }
        self.needs_redraw = true;
    }

    fn move_selection(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            return;
        }
        let cur_pos = self
            .hovered_index
            .and_then(|h| self.filtered.iter().position(|&i| i == h));
        let next_pos = match cur_pos {
            Some(p) => (p as isize + delta).clamp(0, (self.filtered.len() - 1) as isize) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    self.filtered.len() - 1
                }
            }
        };
        let next_idx = self.filtered[next_pos];
        self.hovered_index = Some(next_idx);

        let Some(renderer) = &self.renderer else {
            return;
        };
        let (sw, sh) = renderer.size();
        let rect = self.anims[next_idx].rect;
        match self.layout {
            LayoutMode::Grid | LayoutMode::RiverV => {
                if rect.y < 32.0 {
                    self.scroll_y = (self.scroll_y + rect.y - 32.0).max(0.0);
                } else if rect.y + rect.h > sh - 24.0 {
                    self.scroll_y += (rect.y + rect.h) - (sh - 24.0);
                }
            }
            LayoutMode::RiverH | LayoutMode::Wave => {
                if rect.x < 32.0 {
                    self.scroll_x = (self.scroll_x + rect.x - 32.0).max(0.0);
                } else if rect.x + rect.w > sw - 32.0 {
                    self.scroll_x += (rect.x + rect.w) - (sw - 32.0);
                }
            }
        }
        self.update_window_title();
        self.needs_redraw = true;
    }

    fn step_and_render(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        let elapsed = (now - self.start_time).as_secs_f32();

        if self.is_exiting && self.effect_timer <= 0.0 {
            event_loop.exit();
            return;
        }

        // Update active shader effect
        let effect_intensity = if self.effect_timer > 0.0 {
            self.effect_timer = (self.effect_timer - dt).max(0.0);
            let p = 1.0 - (self.effect_timer / self.effect_duration.max(0.001));
            if matches!(
                self.active_effect,
                EffectType::Collapse | EffectType::Reveal
            ) {
                p
            } else {
                (p * std::f32::consts::PI).sin()
            }
        } else {
            self.active_effect = EffectType::None;
            0.0
        };

        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let mut uploaded_any = false;
        let mut invalidated_any = false;
        // Drain up to 16 decoded thumbnails per frame for snappy scrolling
        for _ in 0..16 {
            let Ok(res) = self.decoder.rx.try_recv() else {
                break;
            };
            match res {
                DecodeResult::ThumbReady {
                    index,
                    width,
                    height,
                    rgba,
                } => {
                    // Clear from in-flight set so if GPU LRU later evicts this thumbnail,
                    // scrolling back will reload it instantaneously from the disk cache!
                    self.requested_thumbs.remove(&index);
                    renderer.upload_thumb(index, width, height, &rgba);
                    uploaded_any = true;
                }
                DecodeResult::ThumbInvalid { index } => {
                    self.requested_thumbs.remove(&index);
                    if let Some(a) = self.anims.get_mut(index) {
                        a.valid = false;
                    }
                    invalidated_any = true;
                }
                DecodeResult::FullReady {
                    request_id,
                    width,
                    height,
                    rgba,
                } => {
                    if request_id == self.preview_request_id && self.preview_index.is_some() {
                        self.preview_aspect = (width as f32) / (height.max(1) as f32);
                        renderer.upload_full_preview(width, height, &rgba);
                        uploaded_any = true;
                    }
                }
            }
        }
        if invalidated_any {
            self.rebuild_filter();
        }

        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let (sw, sh) = renderer.size();
        let base_thumb = self.config.settings.base_thumb_size as f32;
        let base_pad = self.config.settings.base_padding;
        let speed = self.config.settings.anim_speed;
        let lerp_t = (dt * speed).min(1.0);

        let (max_x, max_y) = compute_max_scroll(
            self.layout,
            self.filtered.len(),
            sw,
            sh,
            base_thumb,
            base_pad,
            self.master_scale,
        );
        self.scroll_x = self.scroll_x.clamp(0.0, max_x);
        self.scroll_y = self.scroll_y.clamp(0.0, max_y);

        self.smooth_scroll_x += (self.scroll_x - self.smooth_scroll_x) * lerp_t;
        self.smooth_scroll_y += (self.scroll_y - self.smooth_scroll_y) * lerp_t;

        let mut still_animating = uploaded_any
            || self.effect_timer > 0.0
            || self.layout == LayoutMode::Wave
            || !self.particles.is_empty()
            || (self.scroll_x - self.smooth_scroll_x).abs() > 0.2
            || (self.scroll_y - self.smooth_scroll_y).abs() > 0.2;

        let idle_col = rgba_to_linear_f32(self.config.theme.idle);
        let hover_col = rgba_to_linear_f32(self.config.theme.hover);
        let border_col = rgba_to_linear_f32(self.config.theme.border);
        let ripple_col = rgba_to_linear_f32(self.config.theme.ripple);
        let overlay_col = rgba_to_linear_f32(self.config.theme.overlay);
        let bg_col = rgba_to_linear_f32(self.config.theme.bg);

        let mut cards: Vec<DrawCard> = Vec::with_capacity(96);
        let mut hovered_card_data: Option<(DrawCard, Rect, f32)> = None;

        // Damped spring constants for exaggerated, snappy fly-in & layout morphing
        let stiffness = 190.0f32;
        let damping = 18.0f32;

        for (filtered_pos, &entry_idx) in self.filtered.iter().enumerate() {
            let target = compute_target_rect(
                self.layout,
                filtered_pos,
                sw,
                sh,
                base_thumb,
                base_pad,
                self.master_scale,
                self.smooth_scroll_x,
                self.smooth_scroll_y,
                elapsed,
            );

            let anim = &mut self.anims[entry_idx];
            let ax = (target.x - anim.rect.x) * stiffness - anim.vel_x * damping;
            let ay = (target.y - anim.rect.y) * stiffness - anim.vel_y * damping;
            anim.vel_x += ax * dt;
            anim.vel_y += ay * dt;
            anim.rect.x += anim.vel_x * dt;
            anim.rect.y += anim.vel_y * dt;
            anim.rect.w += (target.w - anim.rect.w) * lerp_t;
            anim.rect.h += (target.h - anim.rect.h) * lerp_t;

            if (target.x - anim.rect.x).abs() > 0.35
                || (target.y - anim.rect.y).abs() > 0.35
                || anim.vel_x.abs() > 0.5
                || anim.vel_y.abs() > 0.5
            {
                still_animating = true;
            }

            let is_hovered = self.hovered_index == Some(entry_idx);
            let hover_target = if is_hovered { 1.0 } else { 0.0 };
            anim.hover += (hover_target - anim.hover) * (dt * speed * 1.4).min(1.0);
            if (hover_target - anim.hover).abs() > 0.01 {
                still_animating = true;
            }

            if !anim.rect.intersects_viewport(sw, sh, base_thumb * 1.8) {
                continue;
            }

            let has_tex = renderer.has_texture(entry_idx);
            if !has_tex && self.requested_thumbs.insert(entry_idx) {
                self.decoder
                    .request_thumb(entry_idx, self.entries[entry_idx].path.clone());
                still_animating = true;
            }

            let load_target = if has_tex { 1.0 } else { 0.0 };
            anim.load_alpha += (load_target - anim.load_alpha) * (dt * 7.0).min(1.0);
            if (load_target - anim.load_alpha).abs() > 0.01 {
                still_animating = true;
            }

            if !anim.rect.intersects_viewport(sw, sh, 40.0) {
                continue;
            }

            let mut draw_rect = anim.rect;
            if anim.hover > 0.001 {
                // Clean, subtle hellpaper-style pop on hover
                let grow = 10.0 * anim.hover * self.master_scale;
                draw_rect.x -= grow * 0.5;
                draw_rect.y -= grow * 0.5;
                draw_rect.w += grow;
                draw_rect.h += grow;
            }

            let entry_path_str = self.entries[entry_idx].path.to_string_lossy();
            let is_fav = self
                .config
                .settings
                .favorites
                .iter()
                .any(|f| f == entry_path_str.as_ref());
            let fill = lerp_rgba(idle_col, hover_col, anim.hover);
            let border = if is_hovered {
                [
                    border_col[0],
                    border_col[1],
                    border_col[2],
                    0.9 * anim.hover,
                ]
            } else if is_fav {
                [0.98, 0.80, 0.35, 0.85]
            } else {
                [0.0; 4]
            };

            let card = DrawCard {
                rect: draw_rect,
                fill_color: fill,
                border_color: border,
                radius: 12.0 * self.master_scale.clamp(0.6, 1.5),
                border_width: if is_hovered || is_fav { 2.0 } else { 0.0 },
                texture_id: if has_tex { Some(entry_idx) } else { None },
                ui_texture_id: None,
                use_full_preview: false,
                alpha: anim.load_alpha,
            };

            if is_hovered {
                hovered_card_data = Some((card, draw_rect, anim.hover));
            } else {
                cards.push(card);
            }
        }

        // Draw hovered card on top with soft multi-layer bloom halo
        if let Some((card, draw_rect, hover_amt)) = hovered_card_data {
            if self.config.effects.bloom && hover_amt > 0.02 {
                for (spread, alpha) in [(26.0f32, 0.14f32), (14.0, 0.24), (6.0, 0.35)] {
                    let s = spread * hover_amt;
                    cards.push(DrawCard {
                        rect: Rect {
                            x: draw_rect.x - s,
                            y: draw_rect.y - s,
                            w: draw_rect.w + s * 2.0,
                            h: draw_rect.h + s * 2.0,
                        },
                        fill_color: [
                            border_col[0],
                            border_col[1],
                            border_col[2],
                            alpha * hover_amt,
                        ],
                        border_color: [0.0; 4],
                        radius: (14.0 + s * 0.5) * self.master_scale.clamp(0.6, 1.5),
                        border_width: 0.0,
                        texture_id: None,
                        ui_texture_id: None,
                        use_full_preview: false,
                        alpha: 1.0,
                    });
                }
            }
            cards.push(card);
        }

        // Update & draw click burst particles
        for pt in &mut self.particles {
            pt.x += pt.vx * dt;
            pt.y += pt.vy * dt;
            pt.vx *= 1.0 - (dt * 3.0).min(0.9);
            pt.vy *= 1.0 - (dt * 3.0).min(0.9);
            pt.life -= dt * 1.8;
            if pt.life > 0.0 {
                let sz = pt.size * pt.life;
                cards.push(DrawCard {
                    rect: Rect {
                        x: pt.x - sz * 0.5,
                        y: pt.y - sz * 0.5,
                        w: sz,
                        h: sz,
                    },
                    fill_color: [ripple_col[0], ripple_col[1], ripple_col[2], pt.life],
                    border_color: [0.0; 4],
                    radius: sz * 0.5,
                    border_width: 0.0,
                    texture_id: None,
                    ui_texture_id: None,
                    use_full_preview: false,
                    alpha: 1.0,
                });
            }
        }
        self.particles.retain(|p| p.life > 0.0);

        // Auto-hide glassmorphic top dock (slides in on top-edge hover or Tab/M)
        let dock_wanted =
            self.preview_index.is_none() && (self.dock_pinned || self.mouse_pos.1 < 56.0);
        let dock_target = if dock_wanted { 1.0 } else { 0.0 };
        self.dock_anim += (dock_target - self.dock_anim) * (dt * 14.0).min(1.0);
        if (dock_target - self.dock_anim).abs() > 0.01 {
            still_animating = true;
        }

        if self.dock_anim > 0.01 {
            let gap = 6.0;
            let total_w: f32 = self.menu_buttons.iter().map(|b| b.width).sum::<f32>()
                + gap * (self.menu_buttons.len().saturating_sub(1) as f32)
                + 20.0;
            let dock_x = (sw - total_w) * 0.5;
            let dock_y = -46.0 + 56.0 * self.dock_anim;
            let dock_h = 38.0;

            // Opaque dark pill backing for crisp menu readability over any desktop
            cards.push(DrawCard {
                rect: Rect {
                    x: dock_x,
                    y: dock_y,
                    w: total_w,
                    h: dock_h,
                },
                fill_color: [0.06, 0.06, 0.09, 0.94 * self.dock_anim],
                border_color: [1.0, 1.0, 1.0, 0.14 * self.dock_anim],
                radius: 19.0,
                border_width: 1.0,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            let mut bx = dock_x + 10.0;
            for btn in &mut self.menu_buttons {
                btn.rect = Rect {
                    x: bx,
                    y: dock_y + 6.0,
                    w: btn.width,
                    h: 26.0,
                };
                bx += btn.width + gap;
                let is_hov = self.hovered_button == Some(btn.action);
                cards.push(DrawCard {
                    rect: btn.rect,
                    fill_color: if is_hov {
                        [
                            border_col[0],
                            border_col[1],
                            border_col[2],
                            0.28 * self.dock_anim,
                        ]
                    } else {
                        [1.0, 1.0, 1.0, 0.04 * self.dock_anim]
                    },
                    border_color: if is_hov {
                        [
                            border_col[0],
                            border_col[1],
                            border_col[2],
                            0.75 * self.dock_anim,
                        ]
                    } else {
                        [0.0; 4]
                    },
                    radius: 13.0,
                    border_width: if is_hov { 1.2 } else { 0.0 },
                    texture_id: None,
                    ui_texture_id: Some(btn.slot),
                    use_full_preview: false,
                    alpha: self.dock_anim,
                });
            }
        }

        // Full-screen preview morphing smoothly from exact thumbnail rect
        let preview_target = if self.preview_index.is_some() {
            1.0
        } else {
            0.0
        };
        self.preview_anim += (preview_target - self.preview_anim) * (dt * speed * 0.9).min(1.0);
        if (preview_target - self.preview_anim).abs() > 0.01 {
            still_animating = true;
        }

        if self.preview_anim > 0.01 {
            cards.push(DrawCard {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: sw,
                    h: sh,
                },
                fill_color: [
                    overlay_col[0],
                    overlay_col[1],
                    overlay_col[2],
                    0.85 * self.preview_anim,
                ],
                border_color: [0.0; 4],
                radius: 0.0,
                border_width: 0.0,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            if let Some(idx) = self.preview_index.or(self.closing_preview_index) {
                let mut target_h = sh * 0.9;
                let mut target_w = target_h * self.preview_aspect;
                if target_w > sw * 0.9 {
                    target_w = sw * 0.9;
                    target_h = target_w / self.preview_aspect.max(0.1);
                }
                let end = Rect {
                    x: (sw - target_w) * 0.5,
                    y: (sh - target_h) * 0.5,
                    w: target_w,
                    h: target_h,
                };
                let start = self.preview_start_rect;
                let t = self.preview_anim;
                let cur = Rect {
                    x: start.x + (end.x - start.x) * t,
                    y: start.y + (end.y - start.y) * t,
                    w: start.w + (end.w - start.w) * t,
                    h: start.h + (end.h - start.h) * t,
                };
                cards.push(DrawCard {
                    rect: cur,
                    fill_color: idle_col,
                    border_color: [border_col[0], border_col[1], border_col[2], 0.5 * t],
                    radius: 12.0,
                    border_width: 2.0,
                    texture_id: Some(idx),
                    ui_texture_id: None,
                    use_full_preview: self.preview_index.is_some() && renderer.has_full_preview(),
                    alpha: 1.0,
                });
            }
        }

        // Floating live search pill at bottom-center when searching or filtered
        if self.is_searching || !self.search_query.is_empty() {
            let pw = 340.0;
            let ph = 34.0;
            cards.push(DrawCard {
                rect: Rect {
                    x: (sw - pw) * 0.5,
                    y: sh - ph - 18.0,
                    w: pw,
                    h: ph,
                },
                fill_color: [0.06, 0.06, 0.10, 0.82],
                border_color: [border_col[0], border_col[1], border_col[2], 0.7],
                radius: 17.0,
                border_width: 1.5,
                texture_id: None,
                ui_texture_id: Some(SEARCH_UI_SLOT),
                use_full_preview: false,
                alpha: 1.0,
            });
        }

        // Floating Settings overlay (`,` key or SET button)
        if self.show_settings {
            cards.push(DrawCard {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: sw,
                    h: sh,
                },
                fill_color: [0.02, 0.02, 0.04, 0.55],
                border_color: [0.0; 4],
                radius: 0.0,
                border_width: 0.0,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            let sw_box = 380.0f32.min(sw - 32.0);
            let row_h = 34.0;
            let row_gap = 8.0;
            let sh_box = 36.0 + self.setting_rows.len() as f32 * (row_h + row_gap);
            let sx = (sw - sw_box) * 0.5;
            let sy = (sh - sh_box) * 0.5;

            cards.push(DrawCard {
                rect: Rect {
                    x: sx,
                    y: sy,
                    w: sw_box,
                    h: sh_box,
                },
                fill_color: [0.04, 0.04, 0.07, 0.97],
                border_color: [border_col[0], border_col[1], border_col[2], 0.75],
                radius: 16.0,
                border_width: 1.5,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            let mut ry = sy + 18.0;
            for row in &mut self.setting_rows {
                row.rect = Rect {
                    x: sx + 20.0,
                    y: ry,
                    w: sw_box - 40.0,
                    h: row_h,
                };
                ry += row_h + row_gap;
                let is_hov = self.hovered_setting == Some(row.item);
                cards.push(DrawCard {
                    rect: row.rect,
                    fill_color: if is_hov {
                        [border_col[0], border_col[1], border_col[2], 0.25]
                    } else {
                        [1.0, 1.0, 1.0, 0.05]
                    },
                    border_color: if is_hov {
                        [border_col[0], border_col[1], border_col[2], 0.8]
                    } else {
                        [1.0, 1.0, 1.0, 0.1]
                    },
                    radius: 10.0,
                    border_width: 1.0,
                    texture_id: None,
                    ui_texture_id: Some(row.slot),
                    use_full_preview: false,
                    alpha: 1.0,
                });
            }
        }

        // Floating confirmation modal (Delete single / Delete duplicates)
        if self.active_modal.is_some() {
            cards.push(DrawCard {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: sw,
                    h: sh,
                },
                fill_color: [0.02, 0.02, 0.04, 0.65],
                border_color: [0.0; 4],
                radius: 0.0,
                border_width: 0.0,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            let mw = 440.0f32.min(sw - 32.0);
            let row_h = 34.0;
            let row_gap = 8.0;
            let mh = 76.0 + self.modal_buttons.len() as f32 * (row_h + row_gap);
            let mx = (sw - mw) * 0.5;
            let my = (sh - mh) * 0.5;

            cards.push(DrawCard {
                rect: Rect {
                    x: mx,
                    y: my,
                    w: mw,
                    h: mh,
                },
                fill_color: [0.04, 0.04, 0.07, 0.98],
                border_color: [border_col[0], border_col[1], border_col[2], 0.8],
                radius: 16.0,
                border_width: 1.5,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            // Modal title
            cards.push(DrawCard {
                rect: Rect {
                    x: mx + 10.0,
                    y: my + 14.0,
                    w: mw - 20.0,
                    h: 36.0,
                },
                fill_color: [0.0; 4],
                border_color: [0.0; 4],
                radius: 0.0,
                border_width: 0.0,
                texture_id: None,
                ui_texture_id: Some(MODAL_TITLE_SLOT),
                use_full_preview: false,
                alpha: 1.0,
            });

            let mut by = my + 58.0;
            for btn in &mut self.modal_buttons {
                btn.rect = Rect {
                    x: mx + 24.0,
                    y: by,
                    w: mw - 48.0,
                    h: row_h,
                };
                by += row_h + row_gap;
                let is_hov = self.hovered_modal_btn == Some(btn.action);
                cards.push(DrawCard {
                    rect: btn.rect,
                    fill_color: if is_hov {
                        [border_col[0], border_col[1], border_col[2], 0.28]
                    } else {
                        [1.0, 1.0, 1.0, 0.06]
                    },
                    border_color: if is_hov {
                        [border_col[0], border_col[1], border_col[2], 0.85]
                    } else {
                        [1.0, 1.0, 1.0, 0.12]
                    },
                    radius: 10.0,
                    border_width: 1.0,
                    texture_id: None,
                    ui_texture_id: Some(btn.slot),
                    use_full_preview: false,
                    alpha: 1.0,
                });
            }
        }

        // Floating `?` help overlay
        if self.show_help {
            cards.push(DrawCard {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: sw,
                    h: sh,
                },
                fill_color: [0.02, 0.02, 0.04, 0.6],
                border_color: [0.0; 4],
                radius: 0.0,
                border_width: 0.0,
                texture_id: None,
                ui_texture_id: None,
                use_full_preview: false,
                alpha: 1.0,
            });

            let hw = 560.0f32.min(sw - 32.0);
            let hh = 384.0f32.min(sh - 32.0);
            cards.push(DrawCard {
                rect: Rect {
                    x: (sw - hw) * 0.5,
                    y: (sh - hh) * 0.5,
                    w: hw,
                    h: hh,
                },
                fill_color: [0.04, 0.04, 0.07, 0.98],
                border_color: [border_col[0], border_col[1], border_col[2], 0.75],
                radius: 16.0,
                border_width: 1.5,
                texture_id: None,
                ui_texture_id: Some(HELP_UI_SLOT),
                use_full_preview: false,
                alpha: 1.0,
            });
        }

        let bg_alpha = if self.config.settings.transparent {
            self.config.settings.bg_opacity
        } else {
            0.25
        };

        let pixel_size = if self.active_effect == EffectType::Pixelate {
            (256.0 * (1.0 - effect_intensity)).max(10.0)
        } else {
            0.0
        };

        let post = PostParams {
            resolution: [sw, sh],
            time: elapsed,
            glitch: if self.active_effect == EffectType::Glitch {
                effect_intensity
            } else {
                0.0
            },
            blur: if self.active_effect == EffectType::Blur {
                effect_intensity
            } else {
                0.0
            },
            pixel_size,
            shake: if self.active_effect == EffectType::Shake {
                effect_intensity
            } else {
                0.0
            },
            collapse: if matches!(
                self.active_effect,
                EffectType::Collapse | EffectType::Reveal
            ) {
                effect_intensity
            } else {
                0.0
            },
            vignette: self.config.effects.vignette,
            grain: self.config.effects.grain,
            bg_alpha,
            _pad: 0.0,
        };

        renderer.render(bg_col, post, &cards);

        self.needs_redraw = still_animating;
        if still_animating && let Some(win) = &self.window {
            win.request_redraw();
        }
    }
}

fn lerp_rgba(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

impl ApplicationHandler for SetwallApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Setwall")
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size(LogicalSize::new(
                self.config.settings.width,
                self.config.settings.height,
            ));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        let renderer = GpuRenderer::new(
            Arc::clone(&window),
            self.config.settings.max_cached_textures,
        );
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.refresh_menu_bar();
        self.update_window_title();
        if let Some(win) = &self.window {
            win.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => self.begin_exit(event_loop),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                self.needs_redraw = true;
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
            }
            WindowEvent::DroppedFile(path) => {
                self.handle_dropped_path(path);
            }
            WindowEvent::CursorMoved { position, .. } => {
                let prev_y = self.mouse_pos.1;
                self.mouse_pos = (position.x as f32, position.y as f32);
                if (prev_y < 56.0) != (self.mouse_pos.1 < 56.0) {
                    self.needs_redraw = true;
                }
                if self.active_modal.is_some() {
                    let m_hit = self
                        .modal_buttons
                        .iter()
                        .find(|b| b.rect.contains(self.mouse_pos.0, self.mouse_pos.1))
                        .map(|b| b.action);
                    if m_hit != self.hovered_modal_btn {
                        self.hovered_modal_btn = m_hit;
                        self.needs_redraw = true;
                    }
                } else if self.hovered_modal_btn.is_some() {
                    self.hovered_modal_btn = None;
                    self.needs_redraw = true;
                }

                if self.show_settings {
                    let s_hit = self
                        .setting_rows
                        .iter()
                        .find(|r| r.rect.contains(self.mouse_pos.0, self.mouse_pos.1))
                        .map(|r| r.item);
                    if s_hit != self.hovered_setting {
                        self.hovered_setting = s_hit;
                        self.needs_redraw = true;
                    }
                } else if self.hovered_setting.is_some() {
                    self.hovered_setting = None;
                    self.needs_redraw = true;
                }

                if self.preview_index.is_none() && self.dock_anim > 0.2 {
                    let btn_hit = self
                        .menu_buttons
                        .iter()
                        .find(|b| b.rect.contains(self.mouse_pos.0, self.mouse_pos.1))
                        .map(|b| b.action);
                    if btn_hit != self.hovered_button {
                        self.hovered_button = btn_hit;
                        self.needs_redraw = true;
                    }
                } else if self.hovered_button.is_some() {
                    self.hovered_button = None;
                    self.needs_redraw = true;
                }

                if self.preview_index.is_none()
                    && !self.is_searching
                    && self.hovered_button.is_none()
                {
                    let mut found = None;
                    for &idx in self.filtered.iter().rev() {
                        if self.anims[idx]
                            .rect
                            .contains(self.mouse_pos.0, self.mouse_pos.1)
                        {
                            found = Some(idx);
                            break;
                        }
                    }
                    if found != self.hovered_index {
                        self.hovered_index = found;
                        self.update_window_title();
                        self.needs_redraw = true;
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * 95.0, y * 95.0),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32 * 1.6, p.y as f32 * 1.6),
                };
                if self.modifiers.control_key() || self.modifiers.super_key() {
                    self.master_scale = (self.master_scale + dy * 0.0012).clamp(0.4, 3.0);
                } else if self.preview_index.is_none() {
                    match self.layout {
                        LayoutMode::RiverH | LayoutMode::Wave => {
                            // Support BOTH horizontal two-finger swipe AND vertical wheel!
                            let primary = if dx.abs() > dy.abs() { dx } else { dy };
                            self.scroll_x -= primary;
                        }
                        LayoutMode::Grid | LayoutMode::RiverV => {
                            self.scroll_y -= dy;
                        }
                    }
                }
                self.needs_redraw = true;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if self.active_modal.is_some() && button == MouseButton::Left {
                    if let Some(action) = self.hovered_modal_btn {
                        self.handle_modal_action(action);
                    }
                } else if self.preview_index.is_some() {
                    self.close_preview();
                } else if self.show_settings && button == MouseButton::Left {
                    if let Some(item) = self.hovered_setting {
                        self.toggle_setting(item);
                    } else {
                        self.show_settings = false;
                        self.needs_redraw = true;
                    }
                } else if button == MouseButton::Left
                    && let Some(action) = self.hovered_button
                {
                    self.handle_menu_action(action);
                } else if button == MouseButton::Left && self.mouse_pos.1 < 56.0 {
                    // Drag the borderless window smoothly from the top edge
                    if let Some(win) = &self.window {
                        let _ = win.drag_window();
                    }
                } else if let Some(idx) = self.hovered_index {
                    match button {
                        MouseButton::Left => self.apply_selected(idx, event_loop),
                        MouseButton::Right => self.open_preview(idx),
                        _ => {}
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if self.active_modal.is_some() {
                    match event.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            self.handle_modal_action(ModalAction::Cancel);
                        }
                        Key::Named(NamedKey::Enter) => {
                            let act = match self.active_modal {
                                Some(ActiveModal::DeleteSingle { .. }) => {
                                    ModalAction::ConfirmDeleteOne
                                }
                                Some(ActiveModal::DeleteDuplicates { ref files })
                                    if !files.is_empty() =>
                                {
                                    ModalAction::ConfirmDeleteDupes
                                }
                                _ => ModalAction::Cancel,
                            };
                            self.handle_modal_action(act);
                        }
                        Key::Character(ref s) => match s.as_str() {
                            "y" | "Y" => {
                                let act = match self.active_modal {
                                    Some(ActiveModal::DeleteSingle { .. }) => {
                                        ModalAction::ConfirmDeleteOne
                                    }
                                    Some(ActiveModal::DeleteDuplicates { ref files })
                                        if !files.is_empty() =>
                                    {
                                        ModalAction::ConfirmDeleteDupes
                                    }
                                    _ => ModalAction::Cancel,
                                };
                                self.handle_modal_action(act);
                            }
                            "a" | "A" => {
                                if matches!(
                                    self.active_modal,
                                    Some(ActiveModal::DeleteSingle { .. })
                                ) {
                                    self.handle_modal_action(ModalAction::ConfirmDeleteNoAsk);
                                }
                            }
                            "n" | "N" => self.handle_modal_action(ModalAction::Cancel),
                            _ => {}
                        },
                        _ => {}
                    }
                } else if self.is_searching {
                    match event.logical_key {
                        Key::Named(NamedKey::Escape) | Key::Named(NamedKey::Enter) => {
                            self.is_searching = false;
                            self.refresh_search_pill();
                            self.update_window_title();
                        }
                        Key::Named(NamedKey::Backspace) => {
                            self.search_query.pop();
                            self.rebuild_filter();
                            self.refresh_search_pill();
                        }
                        Key::Character(ref s) => {
                            self.search_query.push_str(s);
                            self.rebuild_filter();
                            self.refresh_search_pill();
                        }
                        _ => {}
                    }
                    self.needs_redraw = true;
                } else {
                    let cols = self
                        .renderer
                        .as_ref()
                        .map(|r| {
                            grid_columns(
                                r.size().0,
                                self.config.settings.base_thumb_size as f32,
                                self.config.settings.base_padding,
                                self.master_scale,
                            ) as isize
                        })
                        .unwrap_or(1);

                    match event.logical_key {
                        Key::Named(NamedKey::Escape) => {
                            if self.active_modal.is_some() {
                                let m_hit = self
                                    .modal_buttons
                                    .iter()
                                    .find(|b| b.rect.contains(self.mouse_pos.0, self.mouse_pos.1))
                                    .map(|b| b.action);
                                if m_hit != self.hovered_modal_btn {
                                    self.hovered_modal_btn = m_hit;
                                    self.needs_redraw = true;
                                }
                            } else if self.hovered_modal_btn.is_some() {
                                self.hovered_modal_btn = None;
                                self.needs_redraw = true;
                            }

                            if self.show_settings {
                                self.show_settings = false;
                                self.needs_redraw = true;
                            } else if self.show_help {
                                self.show_help = false;
                                self.needs_redraw = true;
                            } else if self.preview_index.is_some() {
                                self.close_preview();
                            } else if !self.search_query.is_empty() {
                                self.search_query.clear();
                                self.rebuild_filter();
                                self.needs_redraw = true;
                            } else {
                                self.begin_exit(event_loop);
                            }
                        }
                        Key::Named(NamedKey::Tab) => {
                            self.dock_pinned = !self.dock_pinned;
                            self.needs_redraw = true;
                        }
                        Key::Named(NamedKey::Enter) => {
                            if let Some(idx) = self.hovered_index {
                                self.apply_selected(idx, event_loop);
                            }
                        }
                        Key::Named(NamedKey::Shift) => {
                            if self.preview_index.is_some() {
                                self.close_preview();
                            } else if let Some(idx) = self.hovered_index {
                                self.open_preview(idx);
                            }
                        }
                        Key::Named(NamedKey::ArrowRight) => self.move_selection(1),
                        Key::Named(NamedKey::ArrowLeft) => self.move_selection(-1),
                        Key::Named(NamedKey::ArrowDown) => {
                            let step = if self.layout == LayoutMode::Grid {
                                cols
                            } else {
                                1
                            };
                            self.move_selection(step);
                        }
                        Key::Named(NamedKey::ArrowUp) => {
                            let step = if self.layout == LayoutMode::Grid {
                                -cols
                            } else {
                                -1
                            };
                            self.move_selection(step);
                        }
                        Key::Character(ref s) => match s.as_str() {
                            "/" => {
                                self.is_searching = true;
                                self.search_query.clear();
                                self.rebuild_filter();
                                self.refresh_search_pill();
                                self.needs_redraw = true;
                            }
                            "?" => {
                                self.show_help = !self.show_help;
                                self.needs_redraw = true;
                            }
                            "q" | "Q" => {
                                if self.show_help {
                                    self.show_help = false;
                                    self.needs_redraw = true;
                                } else {
                                    self.begin_exit(event_loop);
                                }
                            }
                            "m" | "M" => {
                                self.dock_pinned = !self.dock_pinned;
                                self.needs_redraw = true;
                            }
                            "a" | "A" => self.handle_menu_action(MenuAction::AddPictures),
                            "d" | "D" => self.delete_hovered(),
                            "o" | "O" => self.handle_menu_action(MenuAction::ChooseFolder),
                            "r" | "R" => self.handle_menu_action(MenuAction::Rescan),
                            "s" | "S" => self.apply_random(event_loop),
                            "f" => {
                                if let Some(idx) = self.hovered_index {
                                    self.toggle_favorite(idx);
                                }
                            }
                            "F" => {
                                self.favorites_only = !self.favorites_only;
                                self.rebuild_filter();
                                self.needs_redraw = true;
                            }
                            "," => self.handle_menu_action(MenuAction::ToggleSettings),
                            "b" | "B" => self.toggle_setting(SettingItem::Transparent),
                            "t" | "T" => self.toggle_setting(SettingItem::ThemeSync),
                            "l" | "L" => self.move_selection(1),
                            "h" | "H" => self.move_selection(-1),
                            "j" | "J" => {
                                let step = if self.layout == LayoutMode::Grid {
                                    cols
                                } else {
                                    1
                                };
                                self.move_selection(step);
                            }
                            "k" | "K" => {
                                let step = if self.layout == LayoutMode::Grid {
                                    -cols
                                } else {
                                    -1
                                };
                                self.move_selection(step);
                            }
                            "p" | "P" => {
                                self.apply_mode = self.apply_mode.toggle();
                                self.update_window_title();
                            }
                            "1" | "2" | "3" | "4" => {
                                if let Some(d) = s.bytes().next().map(|b| b - b'0')
                                    && let Some(mode) = LayoutMode::from_digit(d)
                                {
                                    self.layout = mode;
                                    self.scroll_x = 0.0;
                                    self.scroll_y = 0.0;
                                    self.refresh_menu_bar();
                                    self.update_window_title();
                                    self.needs_redraw = true;
                                }
                            }
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.step_and_render(event_loop);
            }
            _ => {}
        }

        if self.needs_redraw
            && let Some(win) = &self.window
        {
            win.request_redraw();
        }
    }
}
