use crate::cleanup::{dissolve_coplanar, fill_slivers, fix_t_junctions};
use crate::mesh::{Face, Mesh};
use crate::sharp::edge_key;
use crate::triangulate::triangulate;
use glam::{DVec3, Vec3};
use serde::{Deserialize, Serialize};

const EPSILON: f64 = 1e-5;
/// Deep trees recurse once per level, so the work runs on a thread with a large stack.
const STACK_SIZE: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanOp {
    Union,
    Subtract,
    Intersect,
}

impl BooleanOp {
    pub const ALL: [Self; 3] = [Self::Union, Self::Subtract, Self::Intersect];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Union => "union",
            Self::Subtract => "subtract",
            Self::Intersect => "intersect",
        }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    normal: DVec3,
    w: f64,
}

#[derive(Clone)]
struct Polygon {
    verts: Vec<DVec3>,
    plane: Plane,
    slot: u16,
}

impl Polygon {
    fn new(verts: Vec<DVec3>, slot: u16) -> Option<Self> {
        let normal = (verts[1] - verts[0]).cross(verts[2] - verts[0]).try_normalize()?;
        Some(Self { plane: Plane { normal, w: normal.dot(verts[0]) }, verts, slot })
    }

    fn flip(&mut self) {
        self.verts.reverse();
        self.plane = Plane { normal: -self.plane.normal, w: -self.plane.w };
    }
}

#[derive(Default)]
struct Split {
    coplanar_front: Vec<Polygon>,
    coplanar_back: Vec<Polygon>,
    front: Vec<Polygon>,
    back: Vec<Polygon>,
}

impl Plane {
    fn split(&self, polygon: Polygon, out: &mut Split) {
        let sides: Vec<f64> = polygon.verts.iter().map(|v| self.normal.dot(*v) - self.w).collect();
        let front = sides.iter().any(|d| *d > EPSILON);
        let back = sides.iter().any(|d| *d < -EPSILON);
        match (front, back) {
            (false, false) if self.normal.dot(polygon.plane.normal) > 0.0 => out.coplanar_front.push(polygon),
            (false, false) => out.coplanar_back.push(polygon),
            (true, false) => out.front.push(polygon),
            (false, true) => out.back.push(polygon),
            (true, true) => {
                let (mut f, mut b) = (Vec::new(), Vec::new());
                let n = polygon.verts.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let (vi, vj, di, dj) = (polygon.verts[i], polygon.verts[j], sides[i], sides[j]);
                    if di >= -EPSILON {
                        f.push(vi);
                    }
                    if di <= EPSILON {
                        b.push(vi);
                    }
                    if (di > EPSILON && dj < -EPSILON) || (di < -EPSILON && dj > EPSILON) {
                        let cut = vi.lerp(vj, di / (di - dj));
                        f.push(cut);
                        b.push(cut);
                    }
                }
                let (plane, slot) = (polygon.plane, polygon.slot);
                if f.len() >= 3 {
                    out.front.push(Polygon { verts: f, plane, slot });
                }
                if b.len() >= 3 {
                    out.back.push(Polygon { verts: b, plane, slot });
                }
            }
        }
    }
}

#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<Box<Node>>,
    back: Option<Box<Node>>,
    polygons: Vec<Polygon>,
}

impl Node {
    fn new(polygons: Vec<Polygon>) -> Self {
        let mut node = Self::default();
        node.build(polygons);
        node
    }

    fn children(&mut self) -> impl Iterator<Item = &mut Box<Node>> {
        self.front.iter_mut().chain(self.back.iter_mut())
    }

    fn build(&mut self, polygons: Vec<Polygon>) {
        if polygons.is_empty() {
            return;
        }
        let plane = *self.plane.get_or_insert(polygons[polygons.len() / 2].plane);
        let mut split = Split::default();
        polygons.into_iter().for_each(|p| plane.split(p, &mut split));
        self.polygons.append(&mut split.coplanar_front);
        self.polygons.append(&mut split.coplanar_back);
        if !split.front.is_empty() {
            self.front.get_or_insert_default().build(split.front);
        }
        if !split.back.is_empty() {
            self.back.get_or_insert_default().build(split.back);
        }
    }

    fn invert(&mut self) {
        self.polygons.iter_mut().for_each(Polygon::flip);
        if let Some(plane) = &mut self.plane {
            *plane = Plane { normal: -plane.normal, w: -plane.w };
        }
        std::mem::swap(&mut self.front, &mut self.back);
        self.children().for_each(|n| n.invert());
    }

    /// Removes the parts of `polygons` that lie inside this tree's solid.
    fn clip(&self, polygons: Vec<Polygon>) -> Vec<Polygon> {
        let Some(plane) = self.plane else { return polygons };
        let mut split = Split::default();
        polygons.into_iter().for_each(|p| plane.split(p, &mut split));
        split.front.append(&mut split.coplanar_front);
        split.back.append(&mut split.coplanar_back);
        let mut out = match &self.front {
            Some(front) => front.clip(split.front),
            None => split.front,
        };
        if let Some(back) = &self.back {
            out.extend(back.clip(split.back));
        }
        out
    }

    fn clip_to(&mut self, other: &Node) {
        self.polygons = other.clip(std::mem::take(&mut self.polygons));
        self.children().for_each(|n| n.clip_to(other));
    }

    fn collect(self, out: &mut Vec<Polygon>) {
        out.extend(self.polygons);
        self.front.into_iter().chain(self.back).for_each(|n| n.collect(out));
    }

    fn into_polygons(self) -> Vec<Polygon> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }
}

fn polygons(mesh: &Mesh) -> Vec<Polygon> {
    let mut out = Vec::new();
    for face in &mesh.faces {
        for tri in triangulate(mesh, &face.verts) {
            let verts = tri.map(|v| mesh.positions[v as usize].as_dvec3()).to_vec();
            out.extend(Polygon::new(verts, face.slot));
        }
    }
    out
}

fn combine(a: &Mesh, b: &Mesh, op: BooleanOp) -> Vec<Polygon> {
    let mut a = Node::new(polygons(a));
    let mut b = Node::new(polygons(b));
    // Subtract and intersect are unions of complements:
    // A - B = !(!A + B) and A * B = !(!A + !B).
    if op != BooleanOp::Union {
        a.invert();
    }
    if op == BooleanOp::Intersect {
        b.invert();
    }
    a.clip_to(&b);
    b.clip_to(&a);
    b.invert();
    b.clip_to(&a);
    b.invert();
    a.build(b.into_polygons());
    if op != BooleanOp::Union {
        a.invert();
    }
    a.into_polygons()
}

/// Edges marked as sharp that the cut left whole keep their mark.
fn keep_sharp(mesh: &mut Mesh, sources: [&Mesh; 2], tolerance: f32) {
    let find = |p: Vec3| mesh.positions.iter().position(|q| q.distance(p) < tolerance).map(|v| v as u32);
    let at = |source: &Mesh, v: u32| find(source.positions[v as usize]);
    let edges = sources.iter().flat_map(|m| m.sharp.iter().map(move |&(a, b)| (at(m, a), at(m, b))));
    let found = edges.filter_map(|(a, b)| Some(edge_key(a?, b?))).filter(|(a, b)| a != b).collect();
    mesh.sharp = found;
    mesh.prune_sharp();
}

/// Combines two closed meshes and returns a clean, closed polygon mesh.
pub fn boolean(a: &Mesh, b: &Mesh, op: BooleanOp) -> Result<Mesh, String> {
    if a.faces.is_empty() || b.faces.is_empty() {
        return Ok(match op {
            BooleanOp::Union if a.faces.is_empty() => b.clone(),
            BooleanOp::Intersect => Mesh::default(),
            _ => a.clone(),
        });
    }
    let polygons = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || combine(a, b, op))
            .map_err(|e| format!("boolean worker did not start: {e}"))?
            .join()
            .map_err(|_| "boolean worker failed".to_owned())
    })?;
    let mut mesh = Mesh::default();
    for polygon in polygons {
        let verts: Vec<u32> = polygon.verts.iter().map(|v| mesh.push_vertex(v.as_vec3())).collect();
        mesh.faces.push(Face::new(verts, polygon.slot));
    }
    let scale = mesh.bounds().size().max_element().max(1.0);
    mesh.weld(5e-5 * scale);
    fix_t_junctions(&mut mesh, 1e-4 * scale);
    fill_slivers(&mut mesh, 1e-4 * scale);
    dissolve_coplanar(&mut mesh);
    keep_sharp(&mut mesh, [a, b], 1e-4 * scale);
    Ok(mesh)
}
