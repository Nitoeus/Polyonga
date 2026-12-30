//! Covers a shape with evenly sized faces, and joins shapes with a soft transition.

use crate::csg::BooleanOp;
use crate::field::{Field, Grid};
use crate::mesh::{Bounds, Mesh};
use crate::nets::surface;
use crate::topology::open_edge_count;
use glam::Vec3;

/// Faces along the longest side when no detail is given.
const STEPS: f32 = 48.0;

/// Edge length that suits an object of this size, with two digits.
pub fn suitable_detail(bounds: Bounds) -> f32 {
    let wanted = (bounds.size().max_element() / STEPS).max(1e-5);
    let digit = 10f32.powf(wanted.log10().floor() - 1.0);
    (wanted / digit).ceil() * digit
}

/// Surface of an object whose units have these real lengths, as seen along each of the three
/// axes together. The faces of [`remesh`] follow the axes, so slanted parts get more of them.
pub fn area(mesh: &Mesh, unit: Vec3) -> f32 {
    // An area across one axis grows with the other two.
    let grow = Vec3::new(unit.y * unit.z, unit.x * unit.z, unit.x * unit.y);
    mesh.faces.iter().map(|f| (mesh.area_vector(&f.verts) * grow).abs().element_sum()).sum()
}

/// Number of triangles that [`remesh`] is going to make for a surface of this size.
pub fn estimate(area: f32, detail: f32) -> usize {
    (area / (detail * detail).max(1e-12) * 2.0) as usize
}

/// Builds the surface anew from quads with edges of about `detail`. Sharp edges become a
/// little rounder.
pub fn remesh(mesh: &Mesh, detail: f32) -> Result<Mesh, String> {
    if mesh.faces.is_empty() || open_edge_count(mesh) > 0 {
        return Err("only a closed shape can get an even surface; fill its holes first".into());
    }
    let grid = Grid::around(mesh.bounds(), detail)?;
    let mut field = Field::new(mesh, &grid, detail * 2.0);
    let mut values = std::mem::take(&mut field.distances);
    let out = surface(&grid, &mut values, |i| field.slot(i).unwrap_or_default());
    if out.faces.is_empty() {
        return Err("the detail is too coarse for this shape".into());
    }
    Ok(out)
}

/// Like a boolean, but the shapes flow into each other over a length of `radius`. Without a
/// `detail`, one that suits the size is used.
pub fn blend(a: &Mesh, b: &Mesh, op: BooleanOp, radius: f32, detail: f32) -> Result<Mesh, String> {
    if a.faces.is_empty() || b.faces.is_empty() {
        return crate::csg::boolean(a, b, op);
    }
    if open_edge_count(a) + open_edge_count(b) > 0 {
        return Err("a soft transition needs closed shapes; fill their holes first".into());
    }
    let bounds = if op == BooleanOp::Union { a.bounds().union(b.bounds()) } else { a.bounds() };
    let detail = if detail > 0.0 { detail } else { suitable_detail(bounds) };
    // The transition bulges out a little.
    let room = radius * 0.25;
    let grid = Grid::around(Bounds { min: bounds.min - room, max: bounds.max + room }, detail)?;
    let reach = radius + detail * 2.0;
    let fields = [Field::new(a, &grid, reach), Field::new(b, &grid, reach)];
    // Cutting is the same as keeping what lies in one shape and outside of the other.
    let (sign_a, sign_b) = match op {
        BooleanOp::Union => (1.0, 1.0),
        BooleanOp::Subtract => (-1.0, 1.0),
        BooleanOp::Intersect => (-1.0, -1.0),
    };
    let result = if op == BooleanOp::Union { 1.0 } else { -1.0 };
    let both = |i: usize| (fields[0].distances[i] * sign_a, fields[1].distances[i] * sign_b);
    let mut values: Vec<f32> = (0..grid.len())
        .map(|i| {
            let (x, y) = both(i);
            soft_min(x, y, radius) * result
        })
        .collect();
    Ok(surface(&grid, &mut values, |i| {
        let (x, y) = both(i);
        let (near, other) = if x <= y { (0, 1) } else { (1, 0) };
        fields[near].slot(i).or_else(|| fields[other].slot(i)).unwrap_or_default()
    }))
}

/// Smaller of two values, with a smooth change where they differ by less than `radius`.
fn soft_min(a: f32, b: f32, radius: f32) -> f32 {
    if radius <= 0.0 {
        return a.min(b);
    }
    let near = (radius - (a - b).abs()).max(0.0) / radius;
    a.min(b) - near * near * radius * 0.25
}
