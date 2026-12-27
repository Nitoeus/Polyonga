//! Runs the real program without a window.

#![allow(dead_code, reason = "every test file uses another part")]

use eframe::egui::{Pos2, Role, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use polyonga::app::App;
use polyonga_core::Lang;
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once, PoisonError};

/// The program under test. Graphics drivers crash when several tests open a device at the
/// same time, so only one exists per process.
pub struct Ui {
    harness: Harness<'static, App>,
    _turn: MutexGuard<'static, ()>,
}

impl Deref for Ui {
    type Target = Harness<'static, App>;

    fn deref(&self) -> &Self::Target {
        &self.harness
    }
}

impl DerefMut for Ui {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.harness
    }
}

/// Every test process gets its own data folder, so user settings stay untouched.
pub fn data_dir() -> PathBuf {
    static ONCE: Once = Once::new();
    let program = std::env::current_exe().expect("the test has a path");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(program.file_stem().expect("and a name"));
    ONCE.call_once(|| {
        // Results of an earlier run would change what the tests see.
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("old test data can be removed");
        }
        std::fs::create_dir_all(&dir).expect("temp folder");
        // SAFETY: runs before the tests of this process start any other thread that
        // reads the environment.
        unsafe { std::env::set_var("POLYONGA_DATA_DIR", &dir) };
    });
    dir
}

pub fn start(size: Vec2, lang: Lang, dark: bool) -> Ui {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    data_dir();
    let harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_max_steps(300)
        .wgpu()
        .build_eframe(|cc| App::new(cc).expect("the app starts"));
    let mut ui = Ui { harness, _turn: turn };
    ui.state_mut().editor.settings.lang = lang;
    ui.state_mut().editor.settings.dark = dark;
    ui.run();
    ui
}

pub fn open() -> Ui {
    start(vec2(1360.0, 840.0), Lang::En, true)
}

/// Saves a picture for people when `POLYONGA_SHOTS` names a folder.
pub fn shot(ui: &mut Ui, name: &str) {
    let Some(dir) = std::env::var_os("POLYONGA_SHOTS") else { return };
    let image = ui.render().expect("rendering works");
    let file = std::fs::File::create(PathBuf::from(dir).join(format!("{name}.png"))).expect("the folder exists");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("valid header");
    writer.write_image_data(image.as_raw()).expect("valid pixels");
}

pub fn click(ui: &mut Ui, label: &str) {
    // Other widgets may show the same text, so buttons win.
    match ui.query_by_role_and_label(Role::Button, label) {
        Some(button) => button.click(),
        None => ui.get_by_label(label).click(),
    }
    ui.run();
}

/// Position inside of the 3D view, from 0 to 1.
pub fn in_view(ui: &Ui, x: f32, y: f32) -> Pos2 {
    let rect = ui.get_by_label("3D view").rect();
    pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y)
}

pub fn click_at(ui: &mut Ui, pos: Pos2) {
    ui.hover_at(pos);
    ui.run();
    ui.drag_at(pos);
    ui.step();
    ui.drop_at(pos);
    ui.run();
}

pub fn drag(ui: &mut Ui, from: Pos2, to: Pos2) {
    ui.hover_at(from);
    ui.run();
    ui.drag_at(from);
    ui.step();
    for i in 1..=8 {
        ui.hover_at(from + (to - from) * (i as f32 / 8.0));
        ui.step();
    }
    ui.drop_at(to);
    ui.run();
}

pub fn object_count(ui: &Ui) -> usize {
    ui.state().shared.lock().doc().objects().len()
}
