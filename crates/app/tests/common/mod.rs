//! Runs the real program without a window.

#![allow(dead_code, reason = "every test file uses another part")]

use eframe::egui::{Key, Pos2, Role, Vec2, pos2, vec2};
use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew, wgpu::PowerPreference};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use egui_kittest::wgpu::default_wgpu_setup;
use glam::Vec3;
use polyonga::actions::Action;
use polyonga::app::App;
use polyonga::editor::LeftTab;
use polyonga::mesh_edit::Element;
use polyonga::panels::SHAPES;
use polyonga_core::geometry::{Mesh, Modifier, Shape};
use polyonga_core::{Lang, Object, ObjectModifier};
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

/// Set for a second process that a test starts, which shares its data folder.
pub const CHILD: &str = "POLYONGA_TEST_CHILD";

/// Every test process gets its own data folder, so user settings stay untouched.
pub fn data_dir() -> PathBuf {
    static ONCE: Once = Once::new();
    let program = std::env::current_exe().expect("the test has a path");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(program.file_stem().expect("and a name"));
    ONCE.call_once(|| {
        // Results of an earlier run would change what the tests see.
        if dir.exists() && std::env::var_os(CHILD).is_none() {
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
    start_on(default_wgpu_setup(), size, lang, dark)
}

/// Uses the graphics card. All other tests draw with the processor, if the system offers that,
/// so that every computer gives the same pictures.
pub fn start_on_card(size: Vec2) -> Ui {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.power_preference = PowerPreference::HighPerformance;
    start_on(setup.into(), size, Lang::En, true)
}

fn start_on(setup: WgpuSetup, size: Vec2, lang: Lang, dark: bool) -> Ui {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    data_dir();
    let harness = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_max_steps(300)
        .wgpu_setup(setup)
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
    let button = ui.query_all_by_role_and_label(Role::Button, label).next();
    match button {
        Some(button) => button.click(),
        None => ui.get_by_label(label).click(),
    }
    ui.run();
}

/// Scrolls to a button of a long panel first, because hidden ones cannot be clicked.
pub fn reach(ui: &mut Ui, label: &str) {
    ui.get_by_role_and_label(Role::Button, label).scroll_to_me();
    ui.run();
    click(ui, label);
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

pub fn double_click_at(ui: &mut Ui, pos: Pos2) {
    // A step of the test takes longer than the time for a double click.
    let set = |ui: &Ui, seconds| ui.ctx.options_mut(|o| o.input_options.max_double_click_delay = seconds);
    set(ui, 2.0);
    ui.hover_at(pos);
    for _ in 0..2 {
        ui.drag_at(pos);
        ui.drop_at(pos);
    }
    ui.run();
    set(ui, 0.3);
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

/// Shows the shapes on the left instead of the parts of a kit.
pub fn show_shapes(ui: &mut Ui) {
    let editor = &mut ui.state_mut().editor;
    editor.left_tab = LeftTab::Add;
    editor.kit = SHAPES.into();
}

pub fn object_count(ui: &Ui) -> usize {
    ui.state().shared.lock().doc().objects().len()
}

pub fn act(ui: &mut Ui, action: Action) {
    ui.state_mut().editor.act(action);
    ui.run();
}

/// Adds an object, looks at it and starts to edit it.
pub fn edit(ui: &mut Ui, shape: Shape, modifiers: Vec<Modifier>, element: Element) {
    let shared = ui.state().shared.clone();
    let mut session = shared.lock();
    let mut object = Object::new("thing", Some(shape));
    object.modifiers = modifiers.into_iter().map(ObjectModifier::Geometry).collect();
    let id = session.edit(|doc| doc.add(object)).unwrap();
    session.selection = vec![id];
    ui.state_mut().editor.frame(&session);
    drop(session);
    ui.run();
    ui.key_press(Key::Tab);
    ui.run();
    act(ui, Action::SetElement(element));
    act(ui, Action::Deselect);
    if ui.state().editor.mesh_edit.is_none() {
        act(ui, Action::ToggleMeshEdit);
        act(ui, Action::SetElement(element));
    }
}

pub fn mesh(ui: &Ui) -> Mesh {
    let session = ui.state().shared.lock();
    match &session.doc().objects()[0].shape {
        Some(Shape::Mesh(mesh)) => Mesh::clone(mesh),
        other => panic!("not a mesh: {other:?}"),
    }
}

/// Place of a point of the world on the screen.
pub fn at(ui: &Ui, point: Vec3) -> Pos2 {
    let rect = ui.get_by_label("3D view").rect();
    let uv = ui.state().editor.camera.project(point, rect.aspect_ratio()).expect("in front of the camera");
    pos2(rect.left() + uv.x * rect.width(), rect.top() + uv.y * rect.height())
}
