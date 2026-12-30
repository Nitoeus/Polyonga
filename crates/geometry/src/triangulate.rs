use crate::mesh::Mesh;
use glam::{Vec2, Vec3};

/// Splits a face loop into triangles by ear clipping. Handles concave loops.
pub fn triangulate(mesh: &Mesh, verts: &[u32]) -> Vec<[u32; 3]> {
    let mut out = Vec::with_capacity(verts.len().saturating_sub(2));
    each_triangle(mesh, verts, |triangle| out.push(triangle));
    out
}

/// The same without a list, for work on whole meshes.
pub fn each_triangle(mesh: &Mesh, verts: &[u32], mut found: impl FnMut([u32; 3])) {
    if let &[a, b, c] = verts {
        return found([a, b, c]);
    }
    if verts.len() < 3 {
        return;
    }
    let normal = mesh.area_vector(verts);
    let place = |v: u32| project(mesh.positions[v as usize], normal);
    if let &[a, b, c, d] = verts
        && let Some(triangles) = split_quad([a, b, c, d].map(place))
    {
        return triangles.into_iter().for_each(|t| found(t.map(|i| verts[i])));
    }
    let points: Vec<Vec2> = verts.iter().map(|&v| place(v)).collect();
    triangulate_2d(&points).into_iter().for_each(|t| found(t.map(|i| verts[i])));
}

/// What [`triangulate_2d`] makes of four points, much faster. `None` for the rare ones that
/// need more care.
pub fn split_quad(points: [Vec2; 4]) -> Option<[[usize; 3]; 2]> {
    let ears = [[3, 0, 1], [0, 1, 2], [1, 2, 3], [2, 3, 0]];
    let rests = [[1, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]];
    let shape = |t: [usize; 3]| quality(t.map(|i| points[i]));
    let good = (0..4).filter(|&i| is_ear(&points, &[0, 1, 2, 3], ears[i])).map(|i| (i, shape(ears[i])));
    let (i, _) = good.max_by(|a, b| a.1.total_cmp(&b.1))?;
    let triangles = [ears[i], rests[i]];
    triangles.iter().all(|&t| shape(t) >= FLAT).then_some(triangles)
}

/// Drops the dominant axis of `normal` so that the loop stays counter-clockwise.
pub(crate) fn project(p: Vec3, normal: Vec3) -> Vec2 {
    let a = normal.abs();
    if a.x >= a.y && a.x >= a.z {
        if normal.x >= 0.0 { Vec2::new(p.y, p.z) } else { Vec2::new(p.z, p.y) }
    } else if a.y >= a.z {
        if normal.y >= 0.0 { Vec2::new(p.z, p.x) } else { Vec2::new(p.x, p.z) }
    } else if normal.z >= 0.0 {
        Vec2::new(p.x, p.y)
    } else {
        Vec2::new(p.y, p.x)
    }
}

/// Triangulates a counter-clockwise polygon and returns index triples.
pub fn triangulate_2d(points: &[Vec2]) -> Vec<[usize; 3]> {
    let mut triangles = clip_ears(points);
    remove_flat(points, &mut triangles);
    triangles
}

/// Triangles below this quality have no area worth mentioning.
const FLAT: f32 = 1e-5;

/// Corners on one line can end up in a triangle without area. Swapping its long side with
/// the triangle behind it gives two good ones.
fn remove_flat(points: &[Vec2], triangles: &mut [[usize; 3]]) {
    let is_flat = |t: [usize; 3]| quality(t.map(|i| points[i])) < FLAT;
    for _ in 0..triangles.len() {
        let mut changed = false;
        for i in 0..triangles.len() {
            if !is_flat(triangles[i]) {
                continue;
            }
            let length = |t: &[usize; 3]| points[t[0]].distance_squared(points[t[1]]);
            let [a, b, c] = triangles[i];
            let turns = [[a, b, c], [b, c, a], [c, a, b]];
            let Some(&[a, b, middle]) = turns.iter().max_by(|x, y| length(x).total_cmp(&length(y))) else { continue };
            let behind = triangles.iter().enumerate().find_map(|(j, &[x, y, z])| {
                [[x, y, z], [y, z, x], [z, x, y]].into_iter().find(|t| t[0] == b && t[1] == a).map(|t| (j, t[2]))
            });
            let Some((j, far)) = behind else { continue };
            let (one, two) = ([a, far, middle], [far, b, middle]);
            if j != i && !is_flat(one) && !is_flat(two) {
                (triangles[i], triangles[j]) = (one, two);
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

fn clip_ears(points: &[Vec2]) -> Vec<[usize; 3]> {
    let mut rest: Vec<usize> = (0..points.len()).collect();
    let mut out = Vec::with_capacity(points.len().saturating_sub(2));
    while rest.len() > 3 {
        let n = rest.len();
        // Prefer the ear with the best shape so quads and rings do not turn into slivers.
        let best = (0..n)
            .filter_map(|i| {
                let tri = [rest[(i + n - 1) % n], rest[i], rest[(i + 1) % n]];
                is_ear(points, &rest, tri).then(|| (i, tri, quality(tri.map(|t| points[t]))))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        match best {
            Some((i, tri, _)) => {
                out.push(tri);
                rest.remove(i);
            }
            None => {
                // Self-touching loop: drop a flat corner if there is one, otherwise fan the rest.
                if let Some(i) = (0..n).find(|&i| {
                    let [a, b, c] = [rest[(i + n - 1) % n], rest[i], rest[(i + 1) % n]].map(|t| points[t]);
                    (b - a).perp_dot(c - b).abs() < 1e-9
                }) {
                    out.push([rest[(i + n - 1) % n], rest[i], rest[(i + 1) % n]]);
                    rest.remove(i);
                    continue;
                }
                out.extend((1..n - 1).map(|i| [rest[0], rest[i], rest[i + 1]]));
                return out;
            }
        }
    }
    if let [a, b, c] = rest[..] {
        out.push([a, b, c]);
    }
    out
}

fn quality([a, b, c]: [Vec2; 3]) -> f32 {
    let area = (b - a).perp_dot(c - a);
    let edges = a.distance_squared(b) + b.distance_squared(c) + c.distance_squared(a);
    area / edges.max(f32::MIN_POSITIVE)
}

fn is_ear(points: &[Vec2], rest: &[usize], tri: [usize; 3]) -> bool {
    let [a, b, c] = tri.map(|i| points[i]);
    let scale = a.distance_squared(b).max(b.distance_squared(c));
    if (b - a).perp_dot(c - b) <= scale * 1e-7 {
        return false;
    }
    rest.iter().filter(|i| !tri.contains(i)).all(|&i| {
        let p = points[i];
        if p == a || p == b || p == c {
            return true;
        }
        !((b - a).perp_dot(p - a) >= 0.0 && (c - b).perp_dot(p - b) >= 0.0 && (a - c).perp_dot(p - c) >= 0.0)
    })
}

/// Signed area of a 2D loop; positive when counter-clockwise.
pub fn signed_area(points: &[Vec2]) -> f32 {
    (0..points.len()).map(|i| points[i].perp_dot(points[(i + 1) % points.len()])).sum::<f32>() * 0.5
}

/// True when no two non-adjacent segments of the closed loop cross.
pub fn is_simple(points: &[Vec2]) -> bool {
    let n = points.len();
    let crosses = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
        let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
        side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
    };
    (0..n).all(|i| (i + 1..n).all(|j| !crosses(points[i], points[(i + 1) % n], points[j], points[(j + 1) % n])))
}
