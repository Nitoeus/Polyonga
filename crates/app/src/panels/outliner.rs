use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::widgets::{name, small_icon_button};
use eframe::egui::{
    self, Align2, Color32, Id, LayerId, Order, Rect, Role, ScrollArea, Sense, TextEdit, TextStyle, Ui, WidgetInfo,
    pos2, vec2,
};
use polyonga_core::{Document, Object, ObjectId, Session};
use std::collections::HashSet;
use std::sync::Arc;

const ROW: f32 = 26.0;

/// Interface state, kept in egui's memory because nothing else needs it.
#[derive(Clone, Default)]
struct State {
    open: Arc<HashSet<ObjectId>>,
    renaming: Option<(ObjectId, String)>,
    /// Selection of the last frame.
    seen: Vec<ObjectId>,
}

enum Change {
    Select(ObjectId, bool),
    Toggle(ObjectId),
    Visible(ObjectId, bool),
    Locked(ObjectId, bool),
    Rename(ObjectId, String),
    Reparent(ObjectId, Option<ObjectId>),
}

struct Tree<'a> {
    doc: &'a Document,
    selection: &'a [ObjectId],
    i18n: I18n,
    theme: Theme,
    state: State,
    changes: Vec<Change>,
}

pub fn show(ui: &mut Ui, ed: &mut Editor, session: &mut Session) {
    let memory = Id::unique("outliner");
    let state = ui.data(|d| d.get_temp::<State>(memory)).unwrap_or_default();
    let doc = session.doc().clone();
    let selection = session.selection.clone();
    let mut tree =
        Tree { doc: &doc, selection: &selection, i18n: ed.i18n(), theme: ed.theme(), state, changes: Vec::new() };
    // Something newly selected in the 3D view has to be visible here, too.
    let is_new = |id: &&ObjectId| !tree.state.seen.contains(id);
    let parents = selection.iter().filter(is_new).filter_map(|&id| doc.get(id)?.parent);
    let hidden: Vec<ObjectId> = parents.filter(|p| !tree.state.open.contains(p)).collect();
    for mut id in hidden {
        let open = Arc::make_mut(&mut tree.state.open);
        while open.insert(id)
            && let Some(parent) = doc.get(id).and_then(|o| o.parent)
        {
            id = parent;
        }
    }
    tree.state.seen.clone_from(&selection);
    if doc.is_empty() {
        ui.weak(ed.i18n().t("scene.empty"));
        return;
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for object in doc.children(None) {
            tree.row(ui, object, 0);
        }
        // Dropping on the empty space below moves an object out of its group.
        let rest = ui.allocate_response(ui.available_size().max(vec2(10.0, ROW * 2.0)), Sense::click());
        if let Some(dragged) = rest.dnd_release_payload::<ObjectId>() {
            tree.changes.push(Change::Reparent(*dragged, None));
        }
    });
    let Tree { changes, mut state, .. } = tree;
    for change in changes {
        let result = match change {
            Change::Select(id, extend) => {
                ed.mesh_edit = None;
                session.select(id, extend);
                Ok(())
            }
            Change::Toggle(id) => {
                let open = Arc::make_mut(&mut state.open);
                if !open.remove(&id) {
                    open.insert(id);
                }
                Ok(())
            }
            Change::Visible(id, value) => session.edit(|d| d.get_mut(id).map(|o| o.visible = value)),
            Change::Locked(id, value) => session.edit(|d| d.get_mut(id).map(|o| o.locked = value)),
            Change::Rename(id, name) => session.edit(|d| d.get_mut(id).map(|o| o.name = name)),
            Change::Reparent(id, parent) => session.edit(|d| d.reparent(id, parent)),
        };
        ed.report(result);
    }
    ui.data_mut(|d| d.insert_temp(memory, state));
}

impl Tree<'_> {
    fn row(&mut self, ui: &mut Ui, object: &Object, depth: usize) {
        let id = object.id;
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &object.name));
        let selected = self.selection.contains(&id);
        let theme = self.theme;
        let target = response.dnd_hover_payload::<ObjectId>().is_some_and(|p| *p != id);
        let fill = match (selected, response.hovered() || target) {
            (true, _) => theme.accent.gamma_multiply(0.3),
            (false, true) => theme.raised,
            (false, false) => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(rect, 5.0, fill);

        let children: Vec<Arc<Object>> = self.doc.children(Some(id)).cloned().collect();
        let mut x = rect.left() + 4.0 + depth as f32 * 14.0;
        let cell = |x: f32, size: f32| Rect::from_min_size(pos2(x, rect.center().y - size / 2.0), vec2(size, size));
        let is_open = self.state.open.contains(&id);
        if !children.is_empty() {
            let arrow = ui.interact(cell(x, 16.0), response.id.with("arrow"), Sense::click());
            let icon = if is_open { Icon::Down } else { Icon::Plus };
            icon.paint_centered(ui.painter(), arrow.rect, 11.0, theme.weak);
            if arrow.clicked() {
                self.changes.push(Change::Toggle(id));
            }
        }
        x += 18.0;
        let icon = if object.is_group() { Icon::Group } else { Icon::Shape };
        let color = if object.visible { theme.weak } else { theme.weak.gamma_multiply(0.5) };
        icon.paint_centered(ui.painter(), cell(x, 16.0), 14.0, color);
        x += 21.0;

        let buttons = 50.0;
        let name = Rect::from_min_max(pos2(x, rect.top()), pos2(rect.right() - buttons, rect.bottom()));
        self.name(ui, object, name, selected);
        self.toggles(ui, object, Rect::from_min_max(pos2(rect.right() - buttons, rect.top()), rect.max));

        let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if response.double_clicked() {
            self.state.renaming = Some((id, object.name.clone()));
        } else if response.clicked() {
            self.changes.push(Change::Select(id, extend));
        }
        response.dnd_set_drag_payload(id);
        if let Some(dragged) = response.dnd_release_payload::<ObjectId>()
            && *dragged != id
        {
            // Shapes keep their place next to each other; only groups take children.
            let parent = if object.is_group() { Some(id) } else { object.parent };
            self.changes.push(Change::Reparent(*dragged, parent));
        }
        if response.dragged()
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let layer = LayerId::new(Order::Tooltip, Id::unique("dragged object"));
            let font = TextStyle::Body.resolve(ui.style());
            ui.ctx().layer_painter(layer).text(
                pos + vec2(12.0, 0.0),
                Align2::LEFT_CENTER,
                &object.name,
                font,
                theme.text,
            );
        }
        if is_open {
            for child in &children {
                self.row(ui, child, depth + 1);
            }
        }
    }

    fn name(&mut self, ui: &mut Ui, object: &Object, rect: Rect, selected: bool) {
        if let Some((id, text)) = &mut self.state.renaming
            && *id == object.id
        {
            let response = ui.put(rect, TextEdit::singleline(text));
            name(ui, &response, self.i18n.t("prop.name"));
            if response.lost_focus() {
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    self.changes.push(Change::Rename(object.id, text));
                }
                self.state.renaming = None;
            } else {
                response.request_focus();
            }
            return;
        }
        let faded = if object.visible { 1.0 } else { 0.5 };
        let color = if selected || !object.is_group() { self.theme.text } else { self.theme.text.gamma_multiply(0.9) };
        let font = TextStyle::Body.resolve(ui.style());
        ui.painter_at(rect).text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            &object.name,
            font,
            color.gamma_multiply(faded),
        );
    }

    fn toggles(&mut self, ui: &mut Ui, object: &Object, rect: Rect) {
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout).id_salt(object.id));
        ui.spacing_mut().item_spacing.x = 0.0;
        let icon = if object.visible { Icon::Eye } else { Icon::EyeOff };
        if small_icon_button(&mut ui, &self.theme, icon, self.i18n.t("scene.visible")).clicked() {
            self.changes.push(Change::Visible(object.id, !object.visible));
        }
        let icon = if object.locked { Icon::Lock } else { Icon::Unlock };
        if !object.locked {
            ui.set_opacity(0.35);
        }
        if small_icon_button(&mut ui, &self.theme, icon, self.i18n.t("scene.locked")).clicked() {
            self.changes.push(Change::Locked(object.id, !object.locked));
        }
    }
}
