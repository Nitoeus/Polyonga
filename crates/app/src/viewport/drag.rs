//! Dragging with the left mouse button: what it starts on and what it changes.

use super::View;
use super::gizmo::{Gizmo, Handle, Steps};
use super::grip::AmountArrow;
use super::reference::{Grabbed, grab};
use super::selecting::{click_target, hit};
use super::snap::{Hold, Snap, Target};
use crate::editor::{Editor, Tool};
use crate::mesh_edit::transform_verts;
use eframe::egui::{Modifiers, Pos2};
use glam::{Mat4, Quat, Vec3};
use polyonga_core::geometry::{Mesh, Plane, Shape};
use polyonga_core::{ObjectId, Session};

/// What the left mouse button is currently dragging.
pub enum Drag {
    Handle {
        gizmo: Gizmo,
        handle: Handle,
        from: Vec3,
        start: Start,
    },
    /// The object itself, sliding over the ground.
    Body {
        from: Vec3,
        start: Start,
    },
    Box {
        from: Pos2,
    },
    Paint,
    /// A picture that the model is made after.
    Reference(Grabbed),
    /// The arrow that changes the amount of the last operation.
    Grip {
        arrow: AmountArrow,
        from: Pos2,
    },
}

/// Mirror plane and the counterpart of every vertex.
pub type Mirror = (Plane, Vec<Option<u32>>);

/// State before the drag. Every frame starts from here, so rounding cannot add up.
pub enum Start {
    Objects(Vec<(ObjectId, Mat4)>),
    Verts { mesh: Mesh, verts: Vec<(u32, f32)>, world: Mat4, mirror: Option<Mirror> },
}

/// Ctrl switches snapping off while it is held, or on.
pub fn is_snapping(ed: &Editor, keys: Modifiers) -> bool {
    ed.settings.snap != keys.command
}

/// Smallest step of points, edges and faces, in meters.
const FINEST: f32 = 0.01;

/// Snap steps from the settings.
pub fn steps(ed: &Editor, keys: Modifiers) -> Steps {
    if !is_snapping(ed, keys) {
        return Steps::default();
    }
    let grid = ed.settings.snap_to.grid.then_some(ed.settings.grid);
    Steps { length: grid, angle: Some(ed.settings.angle), factor: Some(0.1) }
}

/// Parts of the grid step that look smooth from this far away. Whole steps suit objects, but
/// a face that jumps by a quarter of the model cannot be placed well.
pub fn fine_steps(ed: &Editor, keys: Modifiers, view: &View, at: Vec3) -> Steps {
    const SMOOTH: f32 = 8.0;
    let mut steps = steps(ed, keys);
    if let Some(length) = &mut steps.length {
        let small = view.unit(at) * SMOOTH;
        for _ in 0..2 {
            if *length > small && *length / 5.0 >= FINEST * 0.99 {
                *length /= 5.0;
            }
        }
    }
    steps
}

pub fn gizmo(ed: &mut Editor, session: &Session) -> Option<Gizmo> {
    if ed.sculpt.is_some() || ed.painting.is_some() || !matches!(ed.tool, Tool::Move | Tool::Rotate | Tool::Scale) {
        return None;
    }
    let doc = session.doc();
    if let Some(edit) = &ed.mesh_edit {
        // One arrow at a time: first the amount of the last operation, then moving.
        if edit.is_cutting() || edit.adjust.as_ref().is_some_and(|a| a.grip.is_some()) {
            return None;
        }
        let (_, rotation, _) = doc.world_matrix(edit.id).to_scale_rotation_translation();
        return Some(Gizmo { is_free: true, ..Gizmo::new(ed.tool, edit.center(doc)?, rotation) });
    }
    let ids = doc.top_level(&session.selection);
    let first = *ids.first()?;
    if ids.iter().any(|&id| doc.is_locked(id)) {
        return None;
    }
    let (_, rotation, position) = doc.world_matrix(first).to_scale_rotation_translation();
    let single = ids.len() == 1;
    let origin = if single && ed.tool != Tool::Rotate { position } else { ed.selection_bounds(session).center() };
    origin.is_finite().then(|| Gizmo::new(ed.tool, origin, if single { rotation } else { Quat::IDENTITY }))
}

pub fn begin(
    view: &View,
    pos: Pos2,
    gizmo: Option<Gizmo>,
    ed: &mut Editor,
    session: &mut Session,
    keys: Modifiers,
) -> Option<Drag> {
    if keys.alt || ed.mesh_edit.as_ref().is_some_and(|e| e.is_cutting()) {
        return None;
    }
    if let Some(arrow) = AmountArrow::new(ed, session, view).filter(|a| a.is_hit(view, pos)) {
        return Some(Drag::Grip { arrow, from: pos });
    }
    if let Some(gizmo) = gizmo
        && let Some(handle) = gizmo.hit(view, pos)
        && let Some(from) = gizmo.grab(handle, view, pos)
        && let Some(start) = start(ed, session)
    {
        return Some(Drag::Handle { gizmo, handle, from, start });
    }
    match ed.tool {
        Tool::Paint => return Some(Drag::Paint),
        Tool::Pick | Tool::Canvas | Tool::Measure => return None,
        _ => {}
    }
    if ed.mesh_edit.is_none()
        && ed.tool == Tool::Move
        && !keys.shift
        && let Some(hit) = hit(view, pos, ed, session)
    {
        let target = click_target(hit.id, ed, session);
        if !session.selection.contains(&target) {
            session.select(target, false);
        }
        return Some(Drag::Body { from: hit.point, start: start(ed, session)? });
    }
    Some(grab(view, pos, ed, session).map_or(Drag::Box { from: pos }, Drag::Reference))
}

fn start(ed: &Editor, session: &Session) -> Option<Start> {
    let doc = session.doc();
    if let Some(edit) = &ed.mesh_edit {
        let mesh = edit.mesh(doc)?.clone();
        let mirror = edit.symmetry.map(|plane| (plane, plane.twins(&mesh)));
        return Some(Start::Verts { verts: edit.weights(&mesh), world: edit.world(doc), mesh, mirror });
    }
    let ids = doc.top_level(&session.selection);
    Some(Start::Objects(ids.into_iter().map(|id| (id, doc.world_matrix(id))).collect()))
}

pub fn apply(change: Mat4, start: &Start, ed: &Editor, session: &mut Session) -> Result<(), String> {
    match start {
        Start::Objects(objects) => {
            session.edit(|doc| objects.iter().try_for_each(|&(id, world)| doc.set_world_matrix(id, change * world)))
        }
        Start::Verts { mesh, verts, world, mirror } => {
            let Some(edit) = &ed.mesh_edit else { return Ok(()) };
            let mut moved = transform_verts(mesh, verts, world.inverse() * change * *world);
            if let Some((plane, twins)) = mirror {
                plane.follow(mesh, &mut moved, verts, twins);
            }
            session.edit(|doc| {
                doc.get_mut(edit.id)?.shape = Some(Shape::Mesh(moved.into()));
                Ok(())
            })
        }
    }
}

/// Prepares snapping to the model for a drag that moves something.
pub fn snap(drag: &Drag, view: &View, pos: Pos2, ed: &mut Editor, session: &Session) -> Option<Snap> {
    if !ed.settings.snap_to.has_targets() {
        return None;
    }
    let (start, hold) = match drag {
        Drag::Handle { gizmo, start, .. } if gizmo.tool == Tool::Move => (start, Hold::Origin(gizmo.origin)),
        Drag::Body { from, start } => (start, Hold::Body { from: *from, pos }),
        _ => return None,
    };
    Some(Snap::new(ed, session, start, view, hold))
}

/// World-space change since the start of a drag that moves something. With a target, the
/// dragged thing lands on it.
pub fn change(
    drag: &Drag,
    view: &View,
    pos: Pos2,
    steps: Steps,
    target: Option<(&Snap, Target)>,
) -> Option<(Mat4, bool)> {
    let snap = |v: f32| steps.length.map_or(v, |s| (v / s).round() * s);
    let on_grid = |v: Vec3| Vec3::new(snap(v.x), snap(v.y), snap(v.z));
    let (free, ways) = match drag {
        Drag::Handle { gizmo, handle, from, .. } => {
            let free = gizmo.grab(*handle, view, pos).map(|to| gizmo.change(*handle, view, *from, to, steps));
            if gizmo.tool != Tool::Move {
                return Some((free?, false));
            }
            (free, gizmo.ways(*handle))
        }
        Drag::Body { from, .. } => {
            let to = view.ray(pos).hit_plane(*from, Vec3::Y);
            (to.map(|to| Mat4::from_translation(on_grid((to - *from).with_y(0.0)))), Vec::new())
        }
        _ => return None,
    };
    if let Some((snap, target)) = target {
        let moved = match drag {
            Drag::Body { from, .. } => on_grid(target.point - *from),
            Drag::Handle { gizmo, .. } if ways.is_empty() => on_grid(target.point - gizmo.origin),
            _ => free?.w_axis.truncate(),
        };
        if let Some(offset) = snap.offset(&target, &ways, moved) {
            return Some((Mat4::from_translation(offset), true));
        }
    }
    Some((free?, false))
}
