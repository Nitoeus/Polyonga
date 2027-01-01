//! Holes for doors and windows. A hole is a shape that is cut out of the wall, so it can be
//! moved and changed later, and deleting it closes the wall again.

mod wall;

pub use wall::{Surface, Wall};

use crate::{Document, Object, ObjectId};
use glam::{Mat4, Vec2, Vec3};
use polyonga_geometry::shape::{BoxShape, Cylinder, Extrude};
use polyonga_geometry::{BooleanOp, Shape};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Least material that is left beside a hole.
const RIM: f32 = 0.01;
/// How far the cut goes beyond the surface, so that nothing thin is left there.
const BEYOND: f32 = 0.01;
const ROUND_SIDES: u32 = 16;
const ARCH_STEPS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoleKind {
    Door,
    Window,
    Round,
    Arched,
}

impl HoleKind {
    pub const ALL: [Self; 4] = [Self::Door, Self::Window, Self::Round, Self::Arched];

    /// Stable key used for names and translations.
    pub fn id(self) -> &'static str {
        match self {
            Self::Door => "door",
            Self::Window => "window",
            Self::Round => "round",
            Self::Arched => "arched",
        }
    }
}

/// What to cut, in meters of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub kind: HoleKind,
    pub width: f32,
    /// Round holes are as high as they are wide.
    pub height: f32,
    /// Fixed height above the bottom of a wall. Without it the hole goes where the pointer is.
    pub lift: Option<f32>,
    /// Without it the hole goes all the way through.
    pub depth: Option<f32>,
}

impl Hole {
    /// The usual size.
    pub fn new(kind: HoleKind) -> Self {
        let (width, height, lift) = match kind {
            HoleKind::Door => (0.9, 2.0, Some(0.0)),
            HoleKind::Window => (1.2, 1.0, None),
            HoleKind::Round => (0.6, 0.6, None),
            HoleKind::Arched => (1.0, 2.1, Some(0.0)),
        };
        Self { kind, width, height, lift, depth: None }
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width, if self.kind == HoleKind::Round { self.width } else { self.height })
    }

    /// The same hole in a size that suits a small wall.
    fn shrunk(self, room: Vec2) -> Self {
        let part = (room * Vec2::new(0.6, 0.8) / self.size()).min_element().min(1.0);
        let short = |length: f32| if part < 1.0 { ((length * part * 100.0).round() / 100.0).max(0.01) } else { length };
        Self { width: short(self.width), height: short(self.height), ..self }
    }

    /// Corners around the middle, counter-clockwise.
    pub fn outline(&self) -> Vec<Vec2> {
        let half = self.size() * 0.5;
        let around = |angle: f32, radius: Vec2| Vec2::new(angle.cos(), angle.sin()) * radius;
        match self.kind {
            HoleKind::Door | HoleKind::Window => {
                vec![-half, Vec2::new(half.x, -half.y), half, Vec2::new(-half.x, half.y)]
            }
            HoleKind::Round => {
                (0..ROUND_SIDES).map(|i| around((i as f32 + 0.5) / ROUND_SIDES as f32 * TAU, half)).collect()
            }
            HoleKind::Arched => {
                let radius = Vec2::new(half.x, half.x.min(self.height));
                let top = Vec2::Y * (half.y - radius.y);
                let arch = (0..=ARCH_STEPS).map(|i| top + around(i as f32 / ARCH_STEPS as f32 * PI, radius));
                [-half, Vec2::new(half.x, -half.y)].into_iter().chain(arch).collect()
            }
        }
    }
}

/// Where a hole goes.
#[derive(Clone, Debug)]
pub struct Spot {
    pub target: ObjectId,
    pub wall: Wall,
    pub hole: Hole,
    pub center: Vec2,
    /// From the surface to the other side of the wall.
    pub thickness: f32,
    /// False when the wall is too small.
    pub fits: bool,
    swatch: u16,
}

impl Surface {
    /// Finds the best place near a point on a face. The distances to the edges are multiples
    /// of `step`, and the middle of the wall attracts. With `can_shrink` a wall that is too
    /// small gets a smaller hole.
    pub fn spot(&self, hole: &Hole, face: usize, point: Vec3, step: Option<f32>, can_shrink: bool) -> Spot {
        let wall = self.wall(face, point, hole.size());
        let mut hole = *hole;
        if can_shrink {
            hole = hole.shrunk(wall.room());
        }
        let size = hole.size();
        hole.lift = hole.lift.filter(|_| wall.is_upright());
        let least = Vec2::new(RIM, hole.lift.unwrap_or(RIM));
        let most = wall.room() - size - RIM;
        let pointed = Vec2::new(point.dot(wall.right), point.dot(wall.up)) - wall.min - size * 0.5;
        let middle = (wall.room() - size) * 0.5;
        let snap = |gap: f32, middle: f32| match step.filter(|s| *s > 0.0) {
            Some(step) if (gap - middle).abs() < step * 0.6 => middle,
            Some(step) => (gap / step).round() * step,
            None => gap,
        };
        let gap = Vec2::new(snap(pointed.x, middle.x), hole.lift.unwrap_or(snap(pointed.y, middle.y)));
        let center = wall.min + gap.min(most).max(least) + size * 0.5;
        Spot {
            target: self.instance.id,
            thickness: self.thickness(&wall, center, size),
            wall,
            hole,
            center,
            fits: (most + 1e-5).cmpge(least).all(),
            swatch: self.instance.mesh.swatches.get(face).copied().unwrap_or(0),
        }
    }
}

impl Spot {
    /// Distances to the left, right, bottom and top edge of the wall.
    pub fn gaps(&self) -> [f32; 4] {
        let half = self.hole.size() * 0.5;
        let (low, high) = (self.center - half - self.wall.min, self.wall.max - self.center - half);
        [low.x, high.x, low.y, high.y]
    }

    /// Corners on the surface.
    pub fn outline(&self) -> Vec<Vec3> {
        self.hole.outline().into_iter().map(|p| self.wall.at(self.center + p, self.wall.level)).collect()
    }

    /// The shape that is cut out, and its place in the world.
    fn cutter(&self) -> (Shape, Mat4) {
        let (wall, size) = (&self.wall, self.hole.size());
        // Almost through would leave a skin that nobody wants.
        let depth = self.hole.depth.filter(|d| (d - self.thickness).abs() > BEYOND);
        let back = wall.level - depth.unwrap_or(self.thickness + BEYOND);
        let front = wall.front + BEYOND;
        let (length, middle) = (front - back, (front + back) * 0.5);
        let bottom = self.center - Vec2::Y * size.y * 0.5;
        let upright = |at: Vec3| {
            Mat4::from_cols(wall.right.extend(0.0), wall.up.extend(0.0), wall.normal.extend(0.0), at.extend(1.0))
        };
        match self.hole.kind {
            HoleKind::Door | HoleKind::Window => {
                (Shape::Box(BoxShape { size: size.extend(length) }), upright(wall.at(bottom, middle)))
            }
            HoleKind::Arched => {
                let points = self.hole.outline().into_iter().map(|p| p + Vec2::Y * size.y * 0.5).collect();
                let shape = Shape::Extrude(Extrude { points, depth: length, taper: 1.0 });
                (shape, upright(wall.at(bottom, middle)))
            }
            HoleKind::Round => {
                let radius = size.x * 0.5;
                let shape = Cylinder { radius, top_radius: radius, height: length, sides: ROUND_SIDES };
                let at = wall.at(self.center, back).extend(1.0);
                let world =
                    Mat4::from_cols(wall.right.extend(0.0), wall.normal.extend(0.0), (-wall.up).extend(0.0), at);
                (Shape::Cylinder(shape), world)
            }
        }
    }
}

impl Document {
    /// Cuts a hole. Returns the shape that was cut out, which stays editable.
    pub fn cut_hole(&mut self, spot: &Spot, name: &str) -> Result<ObjectId, String> {
        if !spot.fits {
            return Err("the hole does not fit on this side".into());
        }
        let (shape, world) = spot.cutter();
        let mut object = Object::new(name, Some(shape.clone()));
        object.colors = vec![spot.swatch];
        let id = self.add(object)?;
        self.set_world_matrix(id, world)?;
        self.boolean(spot.target, id, BooleanOp::Subtract)?;
        // A stretched wall may skew what is in it, which position, turn and size cannot undo.
        let is_skewed = !self.world_matrix(id).abs_diff_eq(world, 1e-3 * (1.0 + world.w_axis.abs().max_element()));
        if is_skewed {
            let mut mesh = shape.build();
            mesh.transform(self.world_matrix(spot.target).inverse() * world);
            let object = self.get_mut(id)?;
            (object.shape, object.transform) = (Some(Shape::Mesh(mesh.into())), Default::default());
        }
        Ok(id)
    }
}
