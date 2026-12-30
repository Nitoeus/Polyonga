use crate::actions::{Action, RigAction};
use crate::commands::Command;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::rigging::RigMode;
use crate::theme::Theme;
use crate::widgets::{check, icon_button, name, sized_icon_button, tile, tile_text_width, tile_width};
use crate::workspace::Workspace;
use eframe::egui::{
    Align2, Area, Button, ComboBox, Context, Id, Order, PopupCloseBehavior, Rect, RichText, Ui, Vec2, vec2,
};
use polyonga_core::Session;
use polyonga_core::geometry::Brush;
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::rig::WeightTool;
use polyonga_render::Light;

/// Views below this width show lists instead of rows of buttons.
const NARROW: f32 = 440.0;

/// How much room a tool gets.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// With its name below the icon.
    Named,
    /// The same with little space around the name. The number makes it a bit narrower still.
    Close(f32),
    Icon(f32),
}

impl Look {
    /// The largest one where all names fit into the view, next to `extra` for other controls.
    fn fit(ui: &Ui, names: &[&str], extra: f32, view: f32) -> Self {
        let room = view - 12.0 - 12.0 - extra;
        let count = names.len() as f32;
        let wide: f32 = names.iter().map(|n| tile_width(ui, n)).sum();
        if wide + count * 4.0 <= room {
            return Self::Named;
        }
        let close: f32 = names.iter().map(|n| Self::close(ui, n)).sum();
        let scale = (room - count * 2.0) / close;
        if scale >= 0.75 { Self::Close(scale.min(1.0)) } else { Self::Icon(if view < 330.0 { 25.0 } else { 30.0 }) }
    }

    fn close(ui: &Ui, name: &str) -> f32 {
        (tile_text_width(ui, name) + 6.0).max(30.0)
    }

    fn size(self, ui: &Ui, name: &str) -> Vec2 {
        match self {
            Self::Named => vec2(tile_width(ui, name), 44.0),
            Self::Close(scale) => vec2((Self::close(ui, name) * scale).floor(), 42.0),
            Self::Icon(size) => vec2(size, size),
        }
    }

    fn gap(self) -> f32 {
        match self {
            Self::Close(_) => 2.0,
            Self::Icon(size) if size < 30.0 => 1.0,
            _ => 4.0,
        }
    }
}

/// Tools of the workspace, floating over the 3D view. Returns where they end.
pub fn show(ctx: &Context, ed: &mut Editor, session: &Session, view: Rect) -> f32 {
    // The tools of clips are on the timeline.
    if ed.workspace == Workspace::Animate || (ed.workspace == Workspace::Rig && ed.rig_target(session).is_none()) {
        return view.top();
    }
    let theme = ed.theme();
    let area = Area::new(Id::unique("tools")).order(Order::Middle).constrain_to(view);
    let area = area.pivot(Align2::CENTER_TOP).fixed_pos(view.center_top() + vec2(0.0, 12.0)).show(ctx, |ui| {
        theme.float_frame().show(ui, |ui| ui.horizontal(|ui| content(ui, ed, session, view.width())));
    });
    area.response.rect.bottom()
}

fn content(ui: &mut Ui, ed: &mut Editor, session: &Session, width: f32) {
    let i18n = ed.i18n();
    let named = |ids: &[String]| ids.iter().map(|id| Command::get(id).name(i18n)).collect::<Vec<_>>();
    if let Some(current) = ed.sculpt.as_ref().map(|s| s.brush) {
        let choices = Brush::ALL.map(|b| (b, format!("sculpt.{}", b.kind())));
        let look = Look::fit(ui, &named(&choices.clone().map(|c| c.1)), 0.0, width);
        brushes(ui, ed, current, &choices, look, Action::SetBrush);
        return;
    }
    if let Some(current) = ed.painting.as_ref().map(|p| p.tool) {
        let choices = PaintTool::ALL.map(|t| (t, format!("painting.{}", t.kind())));
        let look = Look::fit(ui, &named(&choices.clone().map(|c| c.1)), 48.0, width);
        brushes(ui, ed, current, &choices, look, Action::SetPaintTool);
        uv_choice(ui, ed, true);
        return;
    }
    if ed.workspace == Workspace::Rig {
        rig_modes(ui, ed, session, width);
        return;
    }
    let mut names: Vec<_> = ed.workspace.tools().iter().map(|(_, id)| Command::get(id).name(i18n)).collect();
    let extra = match ed.workspace {
        Workspace::Model => {
            names.push(i18n.t("tool.snap"));
            if width < NARROW { 62.0 } else { 100.0 }
        }
        _ if ed.uv.is_open && width < NARROW => {
            names.push(i18n.t("uv.both"));
            0.0
        }
        _ if ed.uv.is_open => 180.0,
        _ if width < NARROW => 94.0,
        _ => 300.0,
    };
    let look = Look::fit(ui, &names, extra, width);
    ui.spacing_mut().item_spacing.x = look.gap();
    for &(tool, id) in ed.workspace.tools() {
        if tool_button(ui, ed, Command::get(id), ed.tool == tool, look) {
            ed.act(Action::SetTool(tool));
        }
    }
    match ed.workspace {
        Workspace::Model => snapping(ui, ed, look, width),
        _ if ed.uv.is_open && width < NARROW => uv_switch(ui, ed, look),
        _ if ed.uv.is_open => uv_choice(ui, ed, false),
        _ => lights(ui, ed, width),
    }
}

fn tool_button(ui: &mut Ui, ed: &Editor, command: &Command, is_current: bool, look: Look) -> bool {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let (name, tip) = (command.name(i18n), i18n.t(command.id));
    let response = match look {
        Look::Icon(size) => sized_icon_button(ui, &theme, command.icon, tip, is_current, size),
        _ => {
            let size = look.size(ui, name);
            tile(ui, &theme, command.icon, [name, tip], is_current, size)
        }
    };
    response.clicked()
}
/// Brushes of a mode, each with its command.
fn brushes<T: Copy + PartialEq>(
    ui: &mut Ui,
    ed: &mut Editor,
    current: T,
    choices: &[(T, String)],
    look: Look,
    action: fn(T) -> Action,
) {
    ui.spacing_mut().item_spacing.x = look.gap();
    for (brush, id) in choices {
        if tool_button(ui, ed, Command::get(id), *brush == current, look) {
            ed.act(action(*brush));
        }
    }
}
fn text_button(ui: &mut Ui, theme: &Theme, text: &str, is_current: bool) -> bool {
    let color = if is_current { theme.on_tint } else { theme.text };
    let fill = if is_current { theme.tint } else { theme.panel };
    let button = Button::selectable(is_current, RichText::new(text).color(color)).fill(fill);
    ui.add(button.min_size(vec2(0.0, 30.0))).clicked()
}

/// Placing bones, posing with them, or painting what they move.
fn rig_modes(ui: &mut Ui, ed: &mut Editor, session: &Session, width: f32) {
    let i18n = ed.i18n();
    let modes = [(RigMode::Joints, "rig.joints"), (RigMode::Pose, "rig.pose"), (RigMode::Weights, "rig.weights")];
    let choices = WeightTool::ALL.map(|t| (t, format!("weights.{}", t.kind())));
    let is_painting = ed.rigging.mode == RigMode::Weights;
    let mut names = modes.map(|(_, id)| Command::get(id).name(i18n)).to_vec();
    if is_painting {
        names.extend(choices.iter().map(|(_, id)| Command::get(id).name(i18n)));
    }
    let look = Look::fit(ui, &names, if is_painting { 12.0 } else { 0.0 }, width);
    ui.spacing_mut().item_spacing.x = look.gap();
    for (mode, id) in modes {
        let command = Command::get(id);
        if tool_button(ui, ed, command, ed.rigging.mode == mode, look) {
            ed.act((command.action)(ed, session));
        }
    }
    if is_painting {
        ui.add_space(8.0);
        brushes(ui, ed, ed.weighting.tool, &choices, look, |tool| Action::Rig(RigAction::Brush(tool)));
    }
}
/// The model alone, or next to its flat surface.
fn uv_choice(ui: &mut Ui, ed: &mut Editor, is_narrow: bool) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    if is_narrow {
        if text_button(ui, &theme, "UV", !ed.uv.hides_view) {
            ed.uv.hides_view = !ed.uv.hides_view;
        }
        return;
    }
    ui.add_space(4.0);
    for (hides, id) in [(true, "uv.only_model"), (false, "uv.both")] {
        if text_button(ui, &theme, i18n.t(id), ed.uv.hides_view == hides) {
            ed.uv.hides_view = hides;
        }
    }
}

/// The same as one tool that is on or off.
fn uv_switch(ui: &mut Ui, ed: &mut Editor, look: Look) {
    let (theme, name) = (ed.theme(), ed.i18n().t("uv.both"));
    let is_on = !ed.uv.hides_view;
    let button = if let Look::Icon(size) = look {
        sized_icon_button(ui, &theme, Icon::Even, name, is_on, size)
    } else {
        let size = look.size(ui, name);
        tile(ui, &theme, Icon::Even, [name, name], is_on, size)
    };
    if button.clicked() {
        ed.uv.hides_view = is_on;
    }
}

/// Lighting of the view, as buttons or as a list where there is little space.
fn lights(ui: &mut Ui, ed: &mut Editor, width: f32) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    ui.add_space(if width < NARROW { 2.0 } else { 10.0 });
    if width < NARROW {
        light_choice(ui, i18n, &mut ed.settings.light, 76.0);
        return;
    }
    for light in Light::ALL {
        if text_button(ui, &theme, i18n.sub("light", light.id()), ed.settings.light == light) {
            ed.act(Action::Light(light));
        }
    }
}

pub fn light_choice(ui: &mut Ui, i18n: I18n, light: &mut Light, width: f32) {
    let list = ComboBox::from_id_salt("light").selected_text(i18n.sub("light", light.id()));
    let list = list.width(width).truncate().show_ui(ui, |ui| {
        for choice in Light::ALL {
            ui.selectable_value(light, choice, i18n.sub("light", choice.id()));
        }
    });
    name(ui, &list.response, i18n.t("light.title"));
}

fn snapping(ui: &mut Ui, ed: &mut Editor, look: Look, width: f32) {
    let (i18n, theme) = (ed.i18n(), ed.theme());
    let is_narrow = width < NARROW;
    ui.add_space(if is_narrow { 2.0 } else { 10.0 });
    let tip = format!("{} ({} m, {}°)", i18n.t("tool.snap"), ed.settings.grid, ed.settings.angle);
    let is_on = ed.settings.snap;
    let button = if let Look::Icon(_) = look {
        icon_button(ui, &theme, Icon::Magnet, &tip, is_on)
    } else {
        let name = i18n.t("tool.snap");
        let size = look.size(ui, name);
        tile(ui, &theme, Icon::Magnet, [name, &tip], is_on, size)
    };
    if button.clicked() {
        ed.settings.snap = !ed.settings.snap;
    }
    let to = ed.settings.snap_to;
    let targets = [(to.points, "snap.point"), (to.edges, "snap.edge"), (to.faces, "snap.face")];
    let first = targets.iter().find(|t| t.0).map_or("snap.none", |t| t.1);
    let shown = if to.grid { format!("{} m", ed.settings.grid) } else { i18n.t(first).to_owned() };
    let steps = ComboBox::from_id_salt("grid step").selected_text(shown);
    let steps = steps.close_behavior(PopupCloseBehavior::CloseOnClickOutside).height(320.0);
    let list = steps.width(if is_narrow { 56.0 } else { 76.0 }).show_ui(ui, |ui| {
        for step in [0.05, 0.1, 0.25, 0.5, 1.0] {
            if ui.selectable_label(ed.settings.grid == step, format!("{step} m")).clicked() {
                ed.settings.grid = step;
                (ed.settings.snap, ed.settings.snap_to.grid) = (true, true);
            }
        }
        ui.add_space(4.0);
        let before = ed.settings.snap_to;
        let to = &mut ed.settings.snap_to;
        for (on, id) in [
            (&mut to.grid, "snap.grid"),
            (&mut to.points, "snap.point"),
            (&mut to.edges, "snap.edge"),
            (&mut to.faces, "snap.face"),
        ] {
            check(ui, &theme, on, i18n.t(id));
        }
        if *to != before {
            ed.settings.snap = true;
        }
    });
    name(ui, &list.response, i18n.t("settings.grid"));
}
