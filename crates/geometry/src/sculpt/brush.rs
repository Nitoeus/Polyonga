use super::{Sculptor, Settings};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brush {
    #[default]
    Inflate,
    Flatten,
    Smooth,
    Pinch,
    Grab,
}

impl Brush {
    pub const ALL: [Self; 5] = [Self::Inflate, Self::Flatten, Self::Smooth, Self::Pinch, Self::Grab];

    pub fn kind(self) -> &'static str {
        match self {
            Self::Inflate => "inflate",
            Self::Flatten => "flatten",
            Self::Smooth => "smooth",
            Self::Pinch => "pinch",
            Self::Grab => "grab",
        }
    }
}

/// A vertex, the real way that it is pulled and how strongly.
pub(super) struct Pull {
    pub vertex: u32,
    pub way: Vec3,
    pub weight: f32,
}

impl Sculptor {
    pub(super) fn pulls(&self, settings: &Settings, place: Vec3, normal: Vec3) -> Vec<Pull> {
        let normal = (normal / self.scale).normalize_or_zero();
        let at = |v: u32| self.mesh.positions[v as usize] * self.scale;
        // The far side of a thin wall stays where it is.
        let facing = |n: Vec3| ((n.dot(normal) + 0.25) * 2.0).clamp(0.0, 1.0);
        let verts = self.weights(place, settings.radius).into_iter().map(|(v, weight)| {
            let own = self.normal(v);
            (v, own, weight * facing(own))
        });
        let verts: Vec<(u32, Vec3, f32)> = verts.filter(|v| v.2 > 0.0).collect();
        let sum = verts.iter().map(|v| v.2).sum::<f32>().max(1e-9);
        let level = verts.iter().map(|&(v, _, w)| at(v) * w).sum::<Vec3>() / sum;
        let up = verts.iter().map(|&(_, n, w)| n * w).sum::<Vec3>().normalize_or(normal);

        let sign = if settings.invert { -1.0 } else { 1.0 };
        let strength = settings.strength.clamp(0.0, 1.0);
        let way = |v: u32, own: Vec3| match settings.brush {
            Brush::Inflate => (own + up).normalize_or(up) * (settings.radius * 0.08 * strength * sign),
            Brush::Flatten => up * ((level - at(v)).dot(up) * 0.6 * strength * sign),
            Brush::Smooth => (self.middle_of_neighbors(v) - at(v)) * strength,
            Brush::Pinch => {
                let inwards = place * self.scale - at(v);
                (inwards - up * inwards.dot(up)) * (0.2 * strength * sign)
            }
            Brush::Grab => Vec3::ZERO,
        };
        verts.iter().map(|&(vertex, own, weight)| Pull { vertex, way: way(vertex, own), weight }).collect()
    }

    /// Normal of the real surface at a vertex.
    fn normal(&self, vertex: u32) -> Vec3 {
        let areas = self.around.of(vertex).iter().map(|&f| self.mesh.area_vector(&self.mesh.faces[f as usize].verts));
        (areas.sum::<Vec3>() / self.scale).normalize_or_zero()
    }

    fn middle_of_neighbors(&self, vertex: u32) -> Vec3 {
        let (mut sum, mut count) = (Vec3::ZERO, 0.0);
        for &f in self.around.of(vertex) {
            let verts = &self.mesh.faces[f as usize].verts;
            let Some(i) = verts.iter().position(|&v| v == vertex) else { continue };
            // Every neighbor of a closed surface is met twice.
            for other in [verts[(i + 1) % verts.len()], verts[(i + verts.len() - 1) % verts.len()]] {
                sum += self.mesh.positions[other as usize];
                count += 1.0;
            }
        }
        if count == 0.0 { self.mesh.positions[vertex as usize] * self.scale } else { sum / count * self.scale }
    }
}
