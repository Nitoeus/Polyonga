use super::Sides;
use crate::mesh::Mesh;
use glam::{DVec3, Vec3};

/// Faces that are connected through edges with exactly two sides.
struct Shell {
    /// Every face, and whether it runs against the first one.
    faces: Vec<(usize, bool)>,
    is_closed: bool,
}

/// Faces that have to be turned around so that every shell points outwards.
pub fn flipped(mesh: &Mesh, sides: &Sides) -> Vec<usize> {
    let shells = shells(mesh, sides);
    let mut flipped = Vec::new();
    for (i, shell) in shells.iter().enumerate() {
        let against = shell.faces.iter().filter(|f| f.1).count();
        let mut turned = against * 2 > shell.faces.len();
        if shell.is_closed {
            let is_inside_out = (volume(mesh, shell) < 0.0) != turned;
            // The inner wall of a hollow body rightly points into the hollow.
            turned ^= is_inside_out && !is_inside(mesh, &shells, i);
        }
        flipped.extend(shell.faces.iter().filter(|f| f.1 != turned).map(|f| f.0));
    }
    flipped.sort_unstable();
    flipped
}

fn shells(mesh: &Mesh, sides: &Sides) -> Vec<Shell> {
    let mut seen = vec![false; mesh.faces.len()];
    let mut shells = Vec::new();
    for first in 0..mesh.faces.len() {
        if std::mem::replace(&mut seen[first], true) {
            continue;
        }
        let mut shell = Shell { faces: vec![(first, false)], is_closed: true };
        let mut i = 0;
        while let Some(&(f, turned)) = shell.faces.get(i) {
            i += 1;
            for (a, b) in mesh.faces[f].edges() {
                let [one, two] = sides[&(a.min(b), a.max(b))][..] else {
                    shell.is_closed = false;
                    continue;
                };
                let other = if one.0 == f { two } else { one };
                if !std::mem::replace(&mut seen[other.0], true) {
                    // Neighbors have to run through their edge in opposite directions.
                    shell.faces.push((other.0, turned != (one.1 == two.1)));
                }
            }
        }
        shells.push(shell);
    }
    shells
}

fn triangles<'a>(mesh: &'a Mesh, shell: &'a Shell) -> impl Iterator<Item = ([Vec3; 3], bool)> + 'a {
    shell.faces.iter().flat_map(move |&(f, turned)| {
        let verts = &mesh.faces[f].verts;
        let point = |i: usize| mesh.positions[verts[i] as usize];
        (1..verts.len().saturating_sub(1)).map(move |i| ([point(0), point(i), point(i + 1)], turned))
    })
}

/// Volume when every face runs like the first one.
fn volume(mesh: &Mesh, shell: &Shell) -> f64 {
    let sum = |([a, b, c], turned): ([Vec3; 3], bool)| {
        let part = a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3())) / 6.0;
        if turned { -part } else { part }
    };
    triangles(mesh, shell).map(sum).sum()
}

/// Whether a shell lies inside an odd number of other closed shells.
fn is_inside(mesh: &Mesh, shells: &[Shell], index: usize) -> bool {
    if shells.len() == 1 {
        return false;
    }
    let start = mesh.positions[mesh.faces[shells[index].faces[0].0].verts[0] as usize].as_dvec3();
    // An odd direction, so that the ray does not run along edges.
    let ray = DVec3::new(0.537_123, 0.681_457, 0.497_311).normalize();
    let others = shells.iter().enumerate().filter(|(i, s)| *i != index && s.is_closed);
    let hits = |shell: &Shell| triangles(mesh, shell).filter(|(t, _)| hit(start, ray, t.map(|p| p.as_dvec3()))).count();
    others.filter(|(_, shell)| hits(shell) % 2 == 1).count() % 2 == 1
}

fn hit(start: DVec3, ray: DVec3, [a, b, c]: [DVec3; 3]) -> bool {
    let (u, v) = (b - a, c - a);
    let p = ray.cross(v);
    let det = u.dot(p);
    if det.abs() < 1e-15 {
        return false;
    }
    let s = (start - a) / det;
    let x = s.dot(p);
    let q = s.cross(u);
    let y = ray.dot(q);
    x >= 0.0 && y >= 0.0 && x + y < 1.0 && v.dot(q) > 1e-9
}
