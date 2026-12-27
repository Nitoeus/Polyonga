use crate::bevel::bevel;
use crate::extras::hash;
use crate::mesh::Mesh;
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    #[default]
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn vec(self) -> Vec3 {
        match self {
            Self::X => Vec3::X,
            Self::Y => Vec3::Y,
            Self::Z => Vec3::Z,
        }
    }
}

/// Non-destructive mesh modifiers, applied in list order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Modifier {
    /// Cuts sharp edges. More `rounds` give a rounder edge.
    Bevel {
        width: f32,
        #[serde(default = "one")]
        rounds: u32,
    },
    /// Moves the shape by `offset` and adds a copy mirrored across the origin.
    Mirror {
        axis: Axis,
        #[serde(default)]
        offset: f32,
    },
    Array {
        count: u32,
        offset: Vec3,
    },
    /// Copies spread evenly around an axis, `radius` away from it.
    RadialArray {
        count: u32,
        #[serde(default)]
        axis: Axis,
        #[serde(default)]
        radius: f32,
    },
    /// Scales the top relative to the bottom.
    Taper {
        amount: f32,
    },
    /// Degrees of twist from bottom to top.
    Twist {
        angle: f32,
    },
    /// Degrees of bend from bottom to top, towards +X.
    Bend {
        angle: f32,
    },
    /// Moves vertices randomly for a hand-made look.
    Jitter {
        amount: f32,
        #[serde(default = "one")]
        seed: u32,
    },
    /// Splits every face into quads.
    Subdivide {
        levels: u32,
    },
}

fn one() -> u32 {
    1
}

impl Modifier {
    pub fn all() -> Vec<Modifier> {
        vec![
            Modifier::Bevel { width: 0.05, rounds: 1 },
            Modifier::Mirror { axis: Axis::X, offset: 0.5 },
            Modifier::Array { count: 3, offset: Vec3::new(1.2, 0.0, 0.0) },
            Modifier::RadialArray { count: 6, axis: Axis::Y, radius: 1.0 },
            Modifier::Taper { amount: 0.6 },
            Modifier::Twist { angle: 45.0 },
            Modifier::Bend { angle: 45.0 },
            Modifier::Jitter { amount: 0.05, seed: 1 },
            Modifier::Subdivide { levels: 1 },
        ]
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Modifier::Bevel { .. } => "bevel",
            Modifier::Mirror { .. } => "mirror",
            Modifier::Array { .. } => "array",
            Modifier::RadialArray { .. } => "radial_array",
            Modifier::Taper { .. } => "taper",
            Modifier::Twist { .. } => "twist",
            Modifier::Bend { .. } => "bend",
            Modifier::Jitter { .. } => "jitter",
            Modifier::Subdivide { .. } => "subdivide",
        }
    }

    /// Number of faces that `apply` makes, known before the work starts. Zero when it only
    /// depends on the shape.
    pub fn faces_after(&self, mesh: &Mesh) -> usize {
        let faces = mesh.faces.len();
        match *self {
            Modifier::Array { count, .. } | Modifier::RadialArray { count, .. } => {
                faces.saturating_mul(count.clamp(1, 256) as usize)
            }
            Modifier::Mirror { .. } => faces.saturating_mul(2),
            Modifier::Subdivide { levels } if levels > 0 => {
                let corners: usize = mesh.faces.iter().map(|f| f.verts.len()).sum();
                corners.saturating_mul(4usize.pow(levels.min(4) - 1))
            }
            _ => 0,
        }
    }

    pub fn apply(&self, mesh: Mesh) -> Mesh {
        match *self {
            Modifier::Bevel { width, rounds } => bevel(&mesh, width, rounds.clamp(1, 3)),
            Modifier::Mirror { axis, offset } => mirror(mesh, axis, offset),
            Modifier::Array { count, offset } => {
                copies(&mesh, (0..count.clamp(1, 256)).map(|i| Mat4::from_translation(offset * i as f32)))
            }
            Modifier::RadialArray { count, axis, radius } => {
                let count = count.clamp(1, 256);
                let out = if axis == Axis::Z { Vec3::X } else { Vec3::Z };
                let step = std::f32::consts::TAU / count as f32;
                copies(
                    &mesh,
                    (0..count).map(|i| {
                        let turn = Quat::from_axis_angle(axis.vec(), i as f32 * step);
                        Mat4::from_quat(turn) * Mat4::from_translation(out * radius)
                    }),
                )
            }
            Modifier::Taper { amount } => deform(mesh, |p, t| {
                let s = 1.0 + (amount.max(0.001) - 1.0) * t;
                Vec3::new(p.x * s, p.y, p.z * s)
            }),
            Modifier::Twist { angle } => deform(mesh, |p, t| Quat::from_rotation_y((angle * t).to_radians()) * p),
            Modifier::Bend { angle } => bend(mesh, angle),
            Modifier::Jitter { amount, seed } => jitter(mesh, amount, seed),
            Modifier::Subdivide { levels } => (0..levels.min(4)).fold(mesh, |m, _| {
                let all: Vec<usize> = (0..m.faces.len()).collect();
                crate::edit::subdivide(&m, &all)
            }),
        }
    }
}

fn copies(mesh: &Mesh, matrices: impl Iterator<Item = Mat4>) -> Mesh {
    let mut out = Mesh::default();
    for matrix in matrices {
        let mut copy = mesh.clone();
        copy.transform(matrix);
        out.append(&copy);
    }
    out
}

fn mirror(mut mesh: Mesh, axis: Axis, offset: f32) -> Mesh {
    let n = axis.vec();
    mesh.translate(n * offset);
    let mut other = mesh.clone();
    other.transform(Mat4::from_scale(Vec3::ONE - n * 2.0));
    mesh.append(&other);
    mesh
}

fn jitter(mut mesh: Mesh, amount: f32, seed: u32) -> Mesh {
    for (i, p) in mesh.positions.iter_mut().enumerate() {
        let i = i as u32 * 3;
        let noise = Vec3::new(hash(i, seed), hash(i + 1, seed), hash(i + 2, seed));
        *p += (noise - 0.5) * 2.0 * amount;
    }
    mesh
}

/// Calls `f` with each vertex and its relative height in 0..1.
fn deform(mut mesh: Mesh, f: impl Fn(Vec3, f32) -> Vec3) -> Mesh {
    let bounds = mesh.bounds();
    let height = bounds.size().y.max(1e-6);
    mesh.positions.iter_mut().for_each(|p| *p = f(*p, (p.y - bounds.min.y) / height));
    mesh
}

fn bend(mesh: Mesh, angle: f32) -> Mesh {
    let bounds = mesh.bounds();
    let total = angle.to_radians();
    if total.abs() < 1e-4 || bounds.size().y < 1e-6 {
        return mesh;
    }
    let radius = bounds.size().y / total;
    let base = bounds.min.y;
    deform(mesh, |p, t| {
        let a = total * t;
        let r = radius - p.x;
        Vec3::new(radius - a.cos() * r, base + a.sin() * r, p.z)
    })
}
