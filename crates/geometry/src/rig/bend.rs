//! Moves the surface along with its bones.

use super::Weights;
use crate::{Mesh, Normals};
use glam::{Affine3A, Mat3A, Vec3, Vec3A};

/// Copies a mesh with its bones moved. The movements are in the space of the mesh.
pub fn bend(
    mesh: &Mesh,
    normals: Option<&Normals>,
    weights: &Weights,
    movements: &[Affine3A],
) -> (Mesh, Option<Normals>) {
    let (mut bent, mut turned) = (mesh.clone(), normals.cloned());
    bend_again(mesh, normals, weights, movements, (&mut bent, turned.as_mut()));
    (bent, turned)
}

/// The same for a copy that was bent before, which saves copying its faces.
pub fn bend_again(
    mesh: &Mesh,
    normals: Option<&Normals>,
    weights: &Weights,
    movements: &[Affine3A],
    (bent, turned): (&mut Mesh, Option<&mut Normals>),
) {
    let mix = |v: usize| {
        let mut sum = Affine3A { matrix3: Mat3A::ZERO, translation: Vec3A::ZERO };
        for &(bone, share) in weights.0[v].iter().filter(|b| b.1 > 0.0) {
            let one = &movements[usize::from(bone)];
            sum.matrix3 += one.matrix3 * share;
            sum.translation += one.translation * share;
        }
        sum
    };
    // Turns normals, right also where the surface is stretched.
    let mut turns = Vec::with_capacity(if normals.is_some() { mesh.positions.len() } else { 0 });
    for (v, (to, &from)) in bent.positions.iter_mut().zip(&mesh.positions).enumerate() {
        let moved = mix(v);
        *to = moved.transform_point3(from);
        if normals.is_some() {
            let [x, y, z] = [moved.matrix3.x_axis, moved.matrix3.y_axis, moved.matrix3.z_axis];
            turns.push(Mat3A::from_cols(y.cross(z), z.cross(x), x.cross(y)));
        }
    }
    if let (Some(normals), Some(turned)) = (normals, turned) {
        turned.follow(normals, mesh, |v, normal| {
            Vec3::from(turns[v as usize] * Vec3A::from(normal)).try_normalize().unwrap_or(normal)
        });
    }
}
