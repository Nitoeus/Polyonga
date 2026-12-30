//! Ready-made skeletons, placed inside of a model by its outline.

mod animal;
mod chain;
mod person;

use super::Solid;
use crate::triangulate::triangulate;
use crate::{Bounds, Mesh};
use glam::Vec3;

/// Cells along the longest side of the model.
const RESOLUTION: usize = 96;

/// Skeletons to begin with. Models face the positive z axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    #[default]
    Person,
    Animal,
    /// A row of bones along the longest side, with this many of them.
    Chain(usize),
}

pub const LONGEST_CHAIN: usize = 32;

/// A bone of a template.
#[derive(Clone, Debug, PartialEq)]
pub struct NewBone {
    pub name: String,
    /// Always earlier in the list.
    pub parent: Option<usize>,
    pub head: Vec3,
    pub tail: Vec3,
    /// Set for the lower bone of an arm or a leg: where the joint above it bends to.
    pub bend: Option<Vec3>,
}

/// A template with the middle between its left and its right side.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub bones: Vec<NewBone>,
    pub middle: f32,
}

impl Template {
    pub fn fit(self, mesh: &Mesh) -> Result<Fitted, String> {
        let triangles: Vec<_> = mesh.faces.iter().flat_map(|f| triangulate(mesh, &f.verts)).collect();
        let bounds = Bounds::from_points(triangles.iter().flatten().map(|&v| mesh.positions[v as usize]));
        if bounds.is_empty() || bounds.size().max_element() <= 0.0 {
            return Err("there is no visible shape for a skeleton".into());
        }
        let body = Body::new(&Solid::new(&mesh.positions, &triangles, RESOLUTION), bounds);
        let bones = match self {
            Self::Person => person::fit(&body),
            Self::Animal => animal::fit(&body),
            Self::Chain(count) => chain::fit(&body, count.clamp(1, LONGEST_CHAIN)),
        };
        Ok(Fitted { bones, middle: body.middle })
    }
}

/// The inside of a model as points, with x measured from its middle.
struct Body {
    points: Vec<Vec3>,
    bounds: Bounds,
    cell: f32,
    middle: f32,
    /// Height of the middle of the lowest cells.
    lowest: f32,
}

impl Body {
    fn new(solid: &Solid, bounds: Bounds) -> Self {
        let points: Vec<Vec3> = solid.cells().collect();
        // A sword in one hand must not move the middle of the body.
        let average = points.iter().map(|p| p.x).sum::<f32>() / points.len().max(1) as f32;
        let mirrored = |middle: f32| {
            let has_twin = |p: &&Vec3| solid.contains(Vec3::new(2.0 * middle - p.x, p.y, p.z));
            points.iter().filter(has_twin).count()
        };
        let middle = [bounds.center().x, 0.0, average].into_iter().rev().max_by_key(|&m| mirrored(m)).unwrap_or(0.0);
        let points: Vec<Vec3> = points.into_iter().map(|p| p - Vec3::X * middle).collect();
        let lowest = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        Self { points, bounds, cell: solid.cell, middle, lowest }
    }

    fn height(&self) -> f32 {
        self.bounds.size().y
    }

    fn floor(&self) -> f32 {
        self.bounds.min.y
    }

    /// Row of cells at a height. Counted from the middle of a cell, because rounding would
    /// leave rows empty where cells begin.
    fn row_at(&self, y: f32) -> usize {
        ((y - self.lowest) / self.cell).round().max(0.0) as usize
    }

    /// Rows of cells from the floor up.
    fn rows(&self) -> Vec<Row> {
        let count = (self.height() / self.cell).ceil() as usize + 1;
        let mut rows: Vec<Row> = (0..count).map(|_| Row::default()).collect();
        for p in &self.points {
            let row = &mut rows[self.row_at(p.y).min(count - 1)];
            let column = (p.x.abs() / self.cell).round() as usize;
            if row.columns.len() <= column {
                row.columns.resize(column + 1, false);
            }
            row.columns[column] = true;
        }
        rows
    }
}

/// Which distances from the middle are filled at one height.
#[derive(Default)]
struct Row {
    columns: Vec<bool>,
}

impl Row {
    fn has_middle(&self) -> bool {
        self.columns.first() == Some(&true)
    }

    /// Cells from the middle to the first gap.
    fn half_width(&self) -> usize {
        self.columns.iter().take_while(|c| **c).count()
    }

    /// Where the first filled part ends, also when it does not begin in the middle.
    fn first_end(&self) -> usize {
        let start = self.columns.iter().position(|c| *c).unwrap_or(0);
        start + self.columns[start..].iter().take_while(|c| **c).count()
    }
}

fn average(points: impl IntoIterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, count) = points.into_iter().fold((Vec3::ZERO, 0), |(sum, count), p| (sum + p, count + 1));
    (count > 0).then(|| sum / count as f32)
}

/// Both sides of the body laid on top of each other.
fn folded(points: &[Vec3]) -> impl Iterator<Item = Vec3> + '_ {
    points.iter().map(|p| p.with_x(p.x.abs()))
}

/// Points at some distances along a line; 0 is its start and 1 its end.
fn slice(points: &[Vec3], from: Vec3, to: Vec3, range: std::ops::RangeInclusive<f32>) -> Option<Vec3> {
    let along = to - from;
    let t = |p: &Vec3| (*p - from).dot(along) / along.length_squared().max(1e-12);
    average(points.iter().copied().filter(|p| range.contains(&t(p))))
}

/// Middle of the points that are the farthest away.
fn farthest(points: &[Vec3], from: Vec3) -> Option<Vec3> {
    let most = points.iter().map(|p| p.distance(from)).fold(0.0, f32::max);
    average(points.iter().copied().filter(|p| p.distance(from) > most * 0.94))
}

/// Collects the bones of a template and repeats limbs on the other side.
struct Builder {
    bones: Vec<NewBone>,
    middle: f32,
}

impl Builder {
    fn new(body: &Body) -> Self {
        Self { bones: Vec::new(), middle: body.middle }
    }

    fn add(&mut self, name: &str, parent: Option<usize>, head: Vec3, tail: Vec3) -> usize {
        let [head, tail] = [head, tail].map(|p| p + Vec3::X * self.middle);
        self.bones.push(NewBone { name: name.into(), parent, head, tail, bend: None });
        self.bones.len() - 1
    }

    /// A row of bones through some places, given for the left side, which is at positive x.
    fn limb(&mut self, names: &[&str], parent: usize, places: &[Vec3], bend: Option<(&str, Vec3)>) {
        for (side, flip) in [("left", 1.0), ("right", -1.0)] {
            let mut parent = parent;
            for (name, ends) in names.iter().zip(places.windows(2)) {
                let [head, tail] = [ends[0], ends[1]].map(|p| p * Vec3::new(flip, 1.0, 1.0));
                parent = self.add(&format!("{side}_{name}"), Some(parent), head, tail);
                self.bones[parent].bend = bend.filter(|b| b.0 == *name).map(|b| b.1);
            }
        }
    }
}
