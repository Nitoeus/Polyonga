//! Fills an outline with holes with faces that need no corner twice.

use crate::triangulate::triangulate_2d;
use glam::Vec2;

fn cross(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

/// Whether `p` lies on the line from `a` to `b`, but not at its ends.
fn is_on(a: Vec2, b: Vec2, p: Vec2) -> bool {
    let along = b - a;
    let t = (p - a).dot(along) / along.length_squared().max(f32::MIN_POSITIVE);
    p != a && p != b && t > 0.0 && t < 1.0 && (a + along * t).distance(p) < 1e-5
}

fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let is_split = |a, b, c, d| (cross(a, b, c) > 0.0) != (cross(a, b, d) > 0.0);
    let is_joined = a == c || a == d || b == c || b == d;
    is_on(a, b, c) || is_on(a, b, d) || !is_joined && is_split(a, b, c, d) && is_split(c, d, a, b)
}

/// Whether the way from `at` to `to` starts inside the filled part, left of the outline.
fn is_inside(before: Vec2, at: Vec2, after: Vec2, to: Vec2) -> bool {
    if cross(before, at, after) >= 0.0 {
        cross(at, to, before) > 0.0 && cross(to, at, after) > 0.0
    } else {
        !(cross(at, to, after) >= 0.0 && cross(to, at, before) >= 0.0)
    }
}

/// Faces that fill the first outline without the others. The first one goes around
/// counterclockwise, the holes clockwise. Numbers count the points of all outlines in a row.
/// `None` when the outlines touch or cross.
pub fn fill(outlines: &[Vec<Vec2>]) -> Option<Vec<Vec<usize>>> {
    let points = outlines.concat();
    let mut start = 0;
    let mut rings = Vec::new();
    for outline in outlines {
        rings.push((start..start + outline.len()).collect::<Vec<_>>());
        start += outline.len();
    }
    let mut holes = rings.split_off(1.min(rings.len()));
    let mut ring = rings.pop()?;
    if holes.is_empty() {
        return Some(vec![ring]);
    }
    while !holes.is_empty() {
        let (i, h, j) = bridge(&points, &ring, &holes)?;
        let hole = holes.swap_remove(h);
        // Goes to the hole, around it, and back the same way.
        let around: Vec<_> = hole[j..].iter().chain(&hole[..=j]).copied().collect();
        let back = ring[i];
        ring.splice(i + 1..i + 1, around.into_iter().chain([back]));
    }
    let corners: Vec<Vec2> = ring.iter().map(|&i| points[i]).collect();
    let triangles = triangulate_2d(&corners).into_iter().map(|t| t.map(|i| ring[i]).to_vec()).collect();
    Some(merge(&points, triangles))
}

/// Shortest free way from the ring to a hole: place in the ring, hole, and place in the hole.
fn bridge(points: &[Vec2], ring: &[usize], holes: &[Vec<usize>]) -> Option<(usize, usize, usize)> {
    let near = |ring: &[usize], i: usize| {
        let n = ring.len();
        [(i + n - 1) % n, i, (i + 1) % n].map(|i| points[ring[i]])
    };
    let is_free = |a: Vec2, b: Vec2, ring: &[usize]| {
        (0..ring.len()).all(|i| !crosses(a, b, points[ring[i]], points[ring[(i + 1) % ring.len()]]))
    };
    let mut best = None;
    let mut shortest = f32::INFINITY;
    for i in 0..ring.len() {
        let [before, a, after] = near(ring, i);
        for (h, hole) in holes.iter().enumerate() {
            for j in 0..hole.len() {
                let length = a.distance_squared(points[hole[j]]);
                if length >= shortest {
                    continue;
                }
                let [hole_before, b, hole_after] = near(hole, j);
                if is_inside(before, a, after, b)
                    && is_inside(hole_before, b, hole_after, a)
                    && is_free(a, b, ring)
                    && holes.iter().all(|hole| is_free(a, b, hole))
                {
                    shortest = length;
                    best = Some((i, h, j));
                }
            }
        }
    }
    best
}
/// Joins triangles to large faces, as long as no face has a corner twice.
fn merge(points: &[Vec2], mut faces: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let mut edges: Vec<(usize, usize)> =
        faces.iter().flat_map(|f| (0..f.len()).map(|i| (f[i], f[(i + 1) % f.len()]))).filter(|e| e.0 < e.1).collect();
    // The shortest lines are the ways across the thin parts. Those stay the longest.
    let length = |e: &(usize, usize)| points[e.0].distance_squared(points[e.1]);
    edges.sort_by(|a, b| length(b).total_cmp(&length(a)));
    let find = |faces: &[Vec<usize>], a: usize, b: usize| {
        faces.iter().enumerate().find_map(|(f, face)| {
            let i = (0..face.len()).find(|&i| face[i] == a && face[(i + 1) % face.len()] == b)?;
            Some((f, i))
        })
    };
    for (a, b) in edges {
        let (Some((one, i)), Some((two, j))) = (find(&faces, a, b), find(&faces, b, a)) else { continue };
        // Both start behind the shared line.
        let turned = |f: usize, i: usize| {
            let mut face = faces[f].clone();
            face.rotate_left(i + 1);
            face
        };
        let (mut whole, other) = (turned(one, i), turned(two, j));
        let extra = &other[1..other.len() - 1];
        if one == two || extra.iter().any(|v| whole.contains(v)) {
            continue;
        }
        whole.extend(extra);
        faces[one] = whole;
        faces.swap_remove(two);
    }
    faces
}
