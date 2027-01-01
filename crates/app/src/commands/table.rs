use super::Mcp::Tool as Does;
use super::make::*;
use super::{Command, Needs};
use crate::actions::{Action, AnimAction, LinkAction, LookAction, RigAction};
use crate::along::AlongAction;
use crate::editor::{Editor, Tool};
use crate::icons::Icon;
use crate::mesh_edit::{Choice, Element, MeshEdit, first_slide};
use crate::morphing::MorphAction;
use crate::rigging::RigMode;
use crate::workspace::Workspace;
use eframe::egui::Key;
use polyonga_core::geometry::edit::{Likeness, Reach, region_border};
use polyonga_core::geometry::paint::PaintTool;
use polyonga_core::geometry::rig::WeightTool;
use polyonga_core::geometry::{Axis, BooleanOp, Brush, DEFAULT_SMOOTH, MeshOp, Place};
use polyonga_core::{Easing, Finish, HoleKind, Pattern, Session, Starter};
use polyonga_export::Format;
use polyonga_render::Light;

/// Switches symmetry on, or off when it is already on.
fn symmetry(ed: &Editor, axis: Axis) -> Action {
    let sculpted = ed.sculpt.as_ref().and_then(|s| s.symmetry);
    let painted = ed.painting.as_ref().and_then(|p| p.symmetry);
    let edited = ed.mesh_edit.as_ref().and_then(|e| e.symmetry);
    let current = edited.or(sculpted).or(painted).map(|plane| plane.axis);
    Action::Symmetry((current != Some(axis)).then_some(axis))
}

fn faces(ed: &Editor) -> Vec<usize> {
    ed.mesh_edit.iter().flat_map(|e| e.faces.iter().copied()).collect()
}

fn edge(ed: &Editor) -> (u32, u32) {
    ed.mesh_edit.as_ref().and_then(|e| e.edges.first().copied()).unwrap_or_default()
}

fn edges(ed: &Editor) -> Vec<(u32, u32)> {
    ed.mesh_edit.iter().flat_map(|e| e.edges.iter().copied()).collect()
}

/// Rounds the selected points or edges, or the border of the selected faces.
fn bevel(ed: &Editor, session: &Session) -> MeshOp {
    let (width, rounds) = (0.1, 1);
    let Some(edit) = &ed.mesh_edit else { return MeshOp::BevelEdges { edges: Vec::new(), width, rounds } };
    let border = || edit.mesh(session.doc()).map(|m| region_border(m, &faces(ed))).unwrap_or_default();
    match edit.element {
        Element::Vertex => MeshOp::BevelVerts { verts: points(ed, session), width },
        Element::Edge => MeshOp::BevelEdges { edges: edges(ed), width, rounds },
        Element::Face => MeshOp::BevelEdges { edges: border(), width, rounds },
    }
}

fn points(ed: &Editor, session: &Session) -> Vec<u32> {
    let touched = |edit: &MeshEdit| edit.mesh(session.doc()).map(|mesh| edit.touched(mesh));
    ed.mesh_edit.as_ref().and_then(touched).unwrap_or_default()
}

pub static COMMANDS: &[Command] = &[
    file("action.new", Icon::Plus, Needs::Nothing, Does("new_project"), |_, _| Action::New).key(CTRL, Key::N),
    file("action.open", Icon::Group, Needs::Nothing, Does("open_project"), |_, _| Action::Open).key(CTRL, Key::O),
    example("example.village", Icon::Group, |_, _| Action::Example("village")),
    example("example.lantern", Icon::Shape, |_, _| Action::Example("lantern")),
    example("example.walker", Icon::Play, |_, _| Action::Example("walker")),
    file("action.save", Icon::Check, Needs::Nothing, Does("save_project"), |_, _| Action::Save).key(CTRL, Key::S),
    file("action.save_as", Icon::Check, Needs::Nothing, Does("save_project"), |_, _| Action::SaveAs).key(SHIFT, Key::S),
    file("action.import_model", Icon::Shape, Needs::Nothing, Does("import_model"), |_, _| Action::ImportModel),
    file("action.import_kit", Icon::Parts, Needs::Nothing, Does("import_model"), |_, _| Action::ImportKit),
    file("export.glb", Icon::Right, Needs::Model, Does("export_model"), |_, _| Action::Export(Format::Glb, false)),
    file("export.fbx", Icon::Right, Needs::Model, Does("export_model"), |_, _| Action::Export(Format::Fbx, false)),
    file("export.obj", Icon::Right, Needs::Model, Does("export_model"), |_, _| Action::Export(Format::Obj, false)),
    file("export.stl", Icon::Right, Needs::Model, Does("export_model"), |_, _| Action::Export(Format::Stl, false)),
    file("action.picture", Icon::Face, Needs::Nothing, Does("save_picture"), |_, _| Action::Picture),
    file("action.turntable", Icon::Rotate, Needs::Nothing, Does("save_picture"), |_, _| Action::Turntable),
    new("action.tour", "menu.view", Icon::Right, Needs::Nothing, PROGRAM, |_, _| Action::Tour),
    file("action.settings", Icon::Settings, Needs::Nothing, PROGRAM, |_, _| Action::Settings),
    file("action.quit", Icon::Close, Needs::Nothing, PROGRAM, |_, _| Action::Quit),
    edit("action.undo", Icon::Undo, Needs::Undo, Does("undo"), |_, _| Action::Undo).key(CTRL, Key::Z),
    edit("action.redo", Icon::Redo, Needs::Redo, Does("undo"), |_, _| Action::Redo).key(CTRL, Key::Y),
    edit("action.cut", Icon::Copy, Needs::Selection, CLIPBOARD, |_, _| Action::Cut).key(CTRL, Key::X),
    edit("action.copy", Icon::Copy, Needs::Selection, CLIPBOARD, |_, _| Action::Copy).key(CTRL, Key::C),
    edit("action.paste", Icon::Copy, Needs::Clipboard, CLIPBOARD, |ed, _| Action::Paste(ed.clipboard.clone()))
        .key(CTRL, Key::V),
    edit("action.duplicate", Icon::Copy, Needs::Selection, Does("duplicate_objects"), |_, _| Action::Duplicate)
        .key(CTRL, Key::D),
    edit("action.scatter", Icon::Scatter, Needs::Selection, Does("scatter"), |_, _| Action::ToggleScatter)
        .key(NONE, Key::Y),
    edit("action.along", Icon::Along, Needs::Selection, Does("scatter"), |_, _| Action::Along(AlongAction::Toggle))
        .key(NONE, Key::P),
    edit("action.edit_row", Icon::Along, Needs::Row, Does("scatter"), |_, _| Action::Along(AlongAction::Edit)),
    edit("action.repeat", Icon::Repeat, Needs::Moved, Does("duplicate_objects"), |_, _| Action::Repeat)
        .key(CTRL, Key::R),
    link("action.duplicate_linked", Needs::Selection, |_, _| Action::Link(LinkAction::Duplicate)).key(SHIFT, Key::D),
    link("action.select_linked", Needs::Linked, |_, _| Action::Link(LinkAction::SelectAll)),
    link("action.unlink", Needs::Linked, |_, _| Action::Link(LinkAction::Unlink)),
    edit("action.delete", Icon::Trash, Needs::Selection, Does("delete_objects"), |_, _| Action::Delete)
        .key(NONE, Key::Delete),
    edit("action.select_all", Icon::Select, Needs::Model, CHOICE, |_, _| Action::SelectAll).key(CTRL, Key::A),
    edit("action.group", Icon::Group, Needs::Selection, Does("group_objects"), |_, _| Action::Group).key(CTRL, Key::G),
    edit("action.ungroup", Icon::Group, Needs::Selection, Does("ungroup"), |_, _| Action::Ungroup).key(SHIFT, Key::G),
    edit("action.drop", Icon::Drop, Needs::Selection, Does("arrange_objects"), |_, _| Action::DropToGround),
    edit("action.flip_x", Icon::Move, Needs::Selection, Does("arrange_objects"), |_, _| Action::Flip(Axis::X)),
    edit("action.flip_y", Icon::Move, Needs::Selection, Does("arrange_objects"), |_, _| Action::Flip(Axis::Y)),
    edit("action.flip_z", Icon::Move, Needs::Selection, Does("arrange_objects"), |_, _| Action::Flip(Axis::Z)),
    edit("action.edit_mesh", Icon::Vertex, Needs::OneShape, Does("edit_mesh"), |_, _| Action::ToggleMeshEdit)
        .key(NONE, Key::Tab),
    edit("action.hole", Icon::Hole(HoleKind::Door), Needs::Model, Does("cut_hole"), |_, _| Action::ToggleHole)
        .key(NONE, Key::H),
    edit("morph.add", Icon::Smile, Needs::OneShape, Does("edit_mesh"), |_, _| Action::Morph(MorphAction::Add)),
    edit("morph.finish", Icon::Check, Needs::Morph, CHOICE, |_, _| Action::Morph(MorphAction::Finish)),
    edit("action.back_to_shape", Icon::Undo, Needs::Edited, Does("edit_mesh"), |_, _| Action::BackToShape),
    edit("action.apply_modifiers", Icon::Check, Needs::Modifiers, Does("edit_mesh"), |_, _| Action::ApplyModifiers),
    edit("action.save_part", Icon::Parts, Needs::Selection, Does("save_part"), |_, _| Action::SavePart),
    edit("look.make_flat", Icon::Shape, Needs::Shape, Does("update_objects"), |_, _| Action::Smooth(0.0)),
    edit("look.make_smooth", Icon::Shape, Needs::Shape, Does("update_objects"), |_, _| Action::Smooth(DEFAULT_SMOOTH)),
    look("look.copy", Needs::Shape, |_, _| Action::CopyLook(LookAction::Copy)).key(SHIFT, Key::C),
    look("look.paste", Needs::Look, |_, _| Action::CopyLook(LookAction::Paste)).key(SHIFT, Key::V),
    look("look.paste_all", Needs::Look, |_, _| Action::CopyLook(LookAction::PasteAll)),
    edit("boolean.subtract", Icon::Shape, Needs::SeveralShapes, Does("boolean"), |_, _| {
        Action::Boolean(BooleanOp::Subtract)
    }),
    edit("boolean.union", Icon::Shape, Needs::SeveralShapes, Does("boolean"), |_, _| Action::Boolean(BooleanOp::Union)),
    edit("boolean.intersect", Icon::Shape, Needs::SeveralShapes, Does("boolean"), |_, _| {
        Action::Boolean(BooleanOp::Intersect)
    }),
    edit("draw.open", Icon::Pencil, Needs::Nothing, Does("add_objects"), |_, _| Action::Draw(Box::default())),
    new("workspace.model", "workspace.title", Icon::Shape, Needs::Nothing, VIEW, |_, _| {
        Action::Enter(Workspace::Model)
    }),
    new("workspace.color", "workspace.title", Icon::Palette, Needs::Nothing, VIEW, |_, _| {
        Action::Enter(Workspace::Color)
    }),
    new("workspace.rig", "workspace.title", Icon::Bone, Needs::Nothing, VIEW, |_, _| Action::Enter(Workspace::Rig)),
    rig("rig.create", Needs::Riggable, |_, _| Action::Rig(RigAction::Create)),
    rig("rig.joints", Needs::Rig, |_, _| Action::Rig(RigAction::Mode(RigMode::Joints))),
    rig("rig.pose", Needs::Rig, |_, _| Action::Rig(RigAction::Mode(RigMode::Pose))),
    rig("rig.weights", Needs::Rig, |_, _| Action::Rig(RigAction::Mode(RigMode::Weights))),
    weights("weights.add", Icon::Plus, Needs::Rig, |_, _| Action::Rig(RigAction::Brush(WeightTool::Add))),
    weights("weights.subtract", Icon::Minus, Needs::Rig, |_, _| Action::Rig(RigAction::Brush(WeightTool::Subtract))),
    weights("weights.smooth", Icon::Soften, Needs::Rig, |_, _| Action::Rig(RigAction::Brush(WeightTool::Smooth))),
    weights("weights.reset", Icon::Undo, Needs::Painted, |_, _| Action::Rig(RigAction::ResetWeights)),
    rig("rig.save_pose", Needs::Rig, |_, _| Action::Rig(RigAction::SavePose)),
    rig("rig.mirror_pose", Needs::Rig, |_, _| Action::Rig(RigAction::MirrorPose)),
    rig("rig.add_bone", Needs::Bone, |_, _| Action::Rig(RigAction::AddBone)),
    rig("rig.delete_bone", Needs::Bone, |_, _| Action::Rig(RigAction::DeleteBone)),
    rig("rig.mirror", Needs::Bone, |_, _| Action::Rig(RigAction::MirrorSide)),
    rig("rig.reset_bone", Needs::Bone, |_, _| Action::Rig(RigAction::ResetBone)),
    rig("rig.reset", Needs::Rig, |_, _| Action::Rig(RigAction::ResetPose)),
    rig("rig.remove", Needs::Rig, |_, _| Action::Rig(RigAction::Remove)),
    new("workspace.animate", "workspace.title", Icon::Play, Needs::Nothing, VIEW, |_, _| {
        Action::Enter(Workspace::Animate)
    }),
    anim("anim.add", Icon::Plus, Needs::Rig, Does("animate"), |_, _| Action::Animate(AnimAction::Add)),
    anim("anim.shapes", Icon::Smile, Needs::Morphs, Does("animate"), |_, _| Action::Animate(AnimAction::Shapes)),
    starter("anim.idle", |_, _| Action::Animate(AnimAction::Starter(Starter::Idle))),
    starter("anim.walk", |_, _| Action::Animate(AnimAction::Starter(Starter::Walk))),
    starter("anim.run", |_, _| Action::Animate(AnimAction::Starter(Starter::Run))),
    starter("anim.jump", |_, _| Action::Animate(AnimAction::Starter(Starter::Jump))),
    anim("anim.mirror", Icon::Symmetry, Needs::Clip, Does("animate"), |_, _| Action::Animate(AnimAction::Mirror)),
    anim("anim.join", Icon::Rotate, Needs::Clip, Does("animate"), |_, _| Action::Animate(AnimAction::Join)),
    anim("anim.ghosts", Icon::Ghosts, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::ToggleGhosts)),
    anim("anim.play", Icon::Play, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Play)).key(NONE, Key::Space),
    anim("anim.key", Icon::Key, Needs::Clip, Does("animate"), |_, _| Action::Animate(AnimAction::Key))
        .key(NONE, Key::K),
    anim("anim.auto", Icon::Record, Needs::Clip, PROGRAM, |_, _| Action::Animate(AnimAction::ToggleAuto)),
    anim("anim.start", Icon::First, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Start)).key(NONE, Key::Home),
    anim("anim.end", Icon::Last, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::End)).key(NONE, Key::End),
    anim("anim.back", Icon::First, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Step(-1)))
        .key(NONE, Key::ArrowLeft),
    anim("anim.forward", Icon::Last, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Step(1)))
        .key(NONE, Key::ArrowRight),
    anim("anim.last_key", Icon::Down, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Jump(false)))
        .key(NONE, Key::ArrowDown),
    anim("anim.next_key", Icon::Up, Needs::Clip, VIEW, |_, _| Action::Animate(AnimAction::Jump(true)))
        .key(NONE, Key::ArrowUp),
    ease("easing.smooth", |_, _| Action::Animate(AnimAction::Ease(Easing::Smooth))),
    ease("easing.linear", |_, _| Action::Animate(AnimAction::Ease(Easing::Linear))),
    ease("easing.speed_up", |_, _| Action::Animate(AnimAction::Ease(Easing::SpeedUp))),
    ease("easing.slow_down", |_, _| Action::Animate(AnimAction::Ease(Easing::SlowDown))),
    ease("easing.hold", |_, _| Action::Animate(AnimAction::Ease(Easing::Hold))),
    tool("tool.select", Icon::Select, Key::Q, CHOICE, |_, _| Action::SetTool(Tool::Select)),
    tool("tool.move", Icon::Move, Key::W, Does("update_objects"), |_, _| Action::SetTool(Tool::Move)),
    tool("tool.rotate", Icon::Rotate, Key::E, Does("update_objects"), |_, _| Action::SetTool(Tool::Rotate)),
    tool("tool.scale", Icon::Scale, Key::R, Does("update_objects"), |_, _| Action::SetTool(Tool::Scale)),
    tool("tool.paint", Icon::Paint, Key::B, Does("update_objects"), |_, _| Action::SetTool(Tool::Paint)),
    new("tool.pick", "mesh.tools", Icon::Picker, Needs::Nothing, CHOICE, |_, _| Action::SetTool(Tool::Pick)),
    tool("tool.measure", Icon::Measure, Key::M, Does("measure"), |_, _| Action::SetTool(Tool::Measure)),
    align("align.x_start", |_, _| Action::Arrange(Axis::X, Some(Place::Start))),
    align("align.x_middle", |_, _| Action::Arrange(Axis::X, Some(Place::Middle))),
    align("align.x_end", |_, _| Action::Arrange(Axis::X, Some(Place::End))),
    spread("align.x_spread", |_, _| Action::Arrange(Axis::X, None)),
    align("align.y_start", |_, _| Action::Arrange(Axis::Y, Some(Place::Start))),
    align("align.y_middle", |_, _| Action::Arrange(Axis::Y, Some(Place::Middle))),
    align("align.y_end", |_, _| Action::Arrange(Axis::Y, Some(Place::End))),
    spread("align.y_spread", |_, _| Action::Arrange(Axis::Y, None)),
    align("align.z_start", |_, _| Action::Arrange(Axis::Z, Some(Place::Start))),
    align("align.z_middle", |_, _| Action::Arrange(Axis::Z, Some(Place::Middle))),
    align("align.z_end", |_, _| Action::Arrange(Axis::Z, Some(Place::End))),
    spread("align.z_spread", |_, _| Action::Arrange(Axis::Z, None)),
    mesh("mesh.symmetry_x", Icon::Symmetry, Needs::Symmetric, Does("edit_mesh"), |ed, _| symmetry(ed, Axis::X)),
    mesh("mesh.symmetry_y", Icon::Symmetry, Needs::Symmetric, Does("edit_mesh"), |ed, _| symmetry(ed, Axis::Y)),
    mesh("mesh.symmetry_z", Icon::Symmetry, Needs::Symmetric, Does("edit_mesh"), |ed, _| symmetry(ed, Axis::Z)),
    mesh("mesh.mirror_half", Icon::Symmetry, Needs::MeshEdit, Does("edit_mesh"), |_, _| Action::MirrorHalf),
    brush("action.sculpt", Icon::Inflate, |_, _| Action::ToggleSculpt),
    brush("sculpt.inflate", Icon::Inflate, |_, _| Action::SetBrush(Brush::Inflate)),
    brush("sculpt.flatten", Icon::Flatten, |_, _| Action::SetBrush(Brush::Flatten)),
    brush("sculpt.smooth", Icon::Soften, |_, _| Action::SetBrush(Brush::Smooth)),
    brush("sculpt.pinch", Icon::Pinch, |_, _| Action::SetBrush(Brush::Pinch)),
    brush("sculpt.grab", Icon::Grab, |_, _| Action::SetBrush(Brush::Grab)),
    brush("sculpt.remesh", Icon::Even, |_, _| Action::Remesh),
    view("view.frame", |_, _| Action::Frame).key(NONE, Key::F),
    new("view.alone", "menu.view", Icon::Alone, Needs::Alone, VIEW, |_, _| Action::ToggleAlone).key(NONE, Key::S),
    new("view.reference", "menu.view", Icon::Reference, Needs::Nothing, Does("set_reference"), |_, _| {
        Action::ReferencePage
    }),
    view("view.front", |_, _| Action::Look(0.0, 0.0)).key(NONE, Key::Num1),
    view("view.back", |_, _| Action::Look(180.0, 0.0)),
    view("view.left", |_, _| Action::Look(-90.0, 0.0)),
    view("view.right", |_, _| Action::Look(90.0, 0.0)).key(NONE, Key::Num3),
    view("view.top", |_, _| Action::Look(0.0, 89.0)).key(NONE, Key::Num7),
    view("view.corner", |_, _| Action::Look(37.0, 26.0)),
    view("view.orthographic", |_, _| Action::ToggleProjection).key(NONE, Key::Num5),
    view("light.day", |_, _| Action::Light(Light::Day)),
    view("light.studio", |_, _| Action::Light(Light::Studio)),
    view("light.sunset", |_, _| Action::Light(Light::Sunset)),
    view("light.night", |_, _| Action::Light(Light::Night)),
    finish("finish.matte", |_, _| Action::Finish(Finish::Matte)),
    finish("finish.metal", |_, _| Action::Finish(Finish::Metal)),
    finish("finish.glass", |_, _| Action::Finish(Finish::Glass)),
    finish("finish.glow", |_, _| Action::Finish(Finish::Glow)),
    paint("uv.unwrap", Icon::Even, "unwrap", |_, _| Action::Unwrap),
    paint("uv.remove", Icon::Trash, "unwrap", |_, _| Action::RemoveUnwrap),
    view("uv.view", |_, _| Action::ToggleUvView),
    paint("texture.none", Icon::Trash, "unwrap", |_, _| Action::Texture(None)),
    paint("texture.checker", Icon::Even, "unwrap", |_, _| Action::Texture(Some(Pattern::Checker))),
    paint("texture.image", Icon::Face, "set_texture", |_, _| Action::TextureFile),
    new("action.bake", "uv.title", Icon::Bake, Needs::Selection, Does("bake"), |_, _| Action::ToggleBaking),
    new("color.picture", "uv.title", Icon::Face, Needs::Model, Does("set_texture"), |_, _| Action::PicturePage),
    new("action.paint", "painting.title", Icon::Paint, Needs::Model, Does("paint"), |_, _| Action::TogglePainting),
    painting("painting.brush", Icon::Paint, |_, _| Action::SetPaintTool(PaintTool::Brush)),
    painting("painting.fill", Icon::Fill, |_, _| Action::SetPaintTool(PaintTool::Fill)),
    painting("painting.smooth", Icon::Soften, |_, _| Action::SetPaintTool(PaintTool::Smooth)),
    painting("painting.erase", Icon::Erase, |_, _| Action::SetPaintTool(PaintTool::Erase)),
    resizing("painting.smaller", Icon::Down, |_, _| Action::ResizeBrush(1.0 / 1.2)).key(NONE, Key::OpenBracket),
    resizing("painting.larger", Icon::Up, |_, _| Action::ResizeBrush(1.2)).key(NONE, Key::CloseBracket),
    view("action.help", |_, _| Action::Help),
    mesh("mesh.vertex", Icon::Vertex, Needs::MeshEdit, CHOICE, |_, _| Action::SetElement(Element::Vertex))
        .key(NONE, Key::Num1),
    mesh("mesh.edge", Icon::Edge, Needs::MeshEdit, CHOICE, |_, _| Action::SetElement(Element::Edge))
        .key(NONE, Key::Num2),
    mesh("mesh.face", Icon::Face, Needs::MeshEdit, CHOICE, |_, _| Action::SetElement(Element::Face))
        .key(NONE, Key::Num3),
    mesh("mesh.extrude", Icon::Extrude, Needs::EdgesOrFaces, Does("edit_mesh"), |ed, _| {
        Action::Mesh(match edges(ed) {
            edges if edges.is_empty() => MeshOp::ExtrudeFaces { faces: faces(ed), distance: 0.25 },
            edges => MeshOp::ExtrudeEdges { edges, distance: 0.25 },
        })
    })
    .key(NONE, Key::X),
    mesh("mesh.inset", Icon::Inset, Needs::Faces, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::InsetFaces { faces: faces(ed), amount: 0.1, together: false })
    })
    .key(NONE, Key::I),
    mesh("mesh.inset_together", Icon::InsetTogether, Needs::Faces, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::InsetFaces { faces: faces(ed), amount: 0.1, together: true })
    }),
    mesh("mesh.bevel", Icon::Bevel, Needs::Elements, Does("edit_mesh"), |ed, session| Action::Mesh(bevel(ed, session)))
        .key(NONE, Key::V),
    mesh("mesh.bridge", Icon::Bridge, Needs::Pair, Does("edit_mesh"), |ed, _| {
        Action::Mesh(match edges(ed) {
            edges if edges.is_empty() => MeshOp::BridgeFaces { faces: faces(ed) },
            edges => MeshOp::BridgeEdges { edges },
        })
    }),
    mesh("mesh.fill", Icon::FillHole, Needs::MeshEdit, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::FillHoles { edges: edges(ed) })
    }),
    mesh("mesh.sharp", Icon::Sharp, Needs::Edges, Does("edit_mesh"), |ed, session| {
        let edges = edges(ed);
        let mesh = ed.mesh_edit.as_ref().and_then(|e| e.mesh(session.doc()));
        // Marking the same edges again takes the marks away.
        let sharp = !mesh.is_some_and(|m| edges.iter().all(|e| m.sharp.contains(e)));
        Action::Mesh(MeshOp::MarkEdges { edges, sharp })
    }),
    mesh("mesh.select_loop", Icon::Loop, Needs::Edges, CHOICE, |_, _| Action::SelectLoop).key(NONE, Key::L),
    choose("mesh.grow", Icon::Grow, Needs::Elements, |_, _| Action::Choose(Choice::Reach(Reach::Grow)))
        .key(NONE, Key::Period),
    choose("mesh.shrink", Icon::Shrink, Needs::Elements, |_, _| Action::Choose(Choice::Reach(Reach::Shrink)))
        .key(NONE, Key::Comma),
    choose("mesh.linked", Icon::Linked, Needs::Elements, |_, _| Action::Choose(Choice::Reach(Reach::Linked)))
        .key(NONE, Key::U),
    choose("mesh.same_color", Icon::Palette, Needs::Faces, |_, _| Action::Choose(Choice::Color)),
    choose("mesh.same_direction", Icon::Extrude, Needs::Faces, |_, _| {
        Action::Choose(Choice::Like(Likeness::Direction))
    }),
    choose("mesh.same_size", Icon::Inset, Needs::Faces, |_, _| Action::Choose(Choice::Like(Likeness::Size))),
    mesh("mesh.connect", Icon::Connect, Needs::Points, Does("edit_mesh"), |ed, session| {
        Action::Mesh(MeshOp::ConnectVerts { verts: points(ed, session) })
    })
    .key(NONE, Key::J),
    mesh("mesh.measured_cut", Icon::MeasuredCut, Needs::OneShape, Does("edit_mesh"), |_, _| Action::ToggleCut)
        .key(NONE, Key::C),
    mesh("mesh.knife", Icon::Knife, Needs::MeshEdit, Does("edit_mesh"), |_, _| Action::ToggleKnife).key(NONE, Key::K),
    mesh("mesh.knife_cut", Icon::Check, Needs::Cut, Does("edit_mesh"), |_, _| Action::FinishKnife)
        .key(NONE, Key::Enter),
    mesh("mesh.soft", Icon::Vertex, Needs::MeshEdit, Does("edit_mesh"), |_, _| Action::ToggleSoft).key(NONE, Key::O),
    mesh("mesh.subdivide", Icon::Subdivide, Needs::Faces, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::SubdivideFaces { faces: faces(ed) })
    }),
    mesh("mesh.flip", Icon::Flip, Needs::Faces, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::FlipFaces { faces: faces(ed) })
    }),
    mesh("mesh.loop_cut", Icon::LoopCut, Needs::OneEdge, Does("edit_mesh"), |ed, _| {
        Action::Mesh(MeshOp::LoopCut { edge: edge(ed), position: 0.5 })
    }),
    mesh("mesh.slide", Icon::Slide, Needs::Edges, Does("edit_mesh"), |ed, session| {
        let mesh = ed.mesh_edit.as_ref().and_then(|e| e.mesh(session.doc()));
        let position = mesh.map_or(0.25, |m| first_slide(m, &edges(ed)));
        Action::Mesh(MeshOp::SlideEdges { edges: edges(ed), position })
    })
    .key(NONE, Key::G),
    mesh("mesh.merge", Icon::Merge, Needs::Points, Does("edit_mesh"), |ed, session| {
        Action::Mesh(MeshOp::MergeVerts { verts: points(ed, session) })
    }),
];
