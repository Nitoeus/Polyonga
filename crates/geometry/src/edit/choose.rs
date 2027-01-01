//! Changing what is selected: more of it, less of it, or what is like it.

use crate::mesh::Mesh;
use glam::{IVec3, Vec3};
use std::collections::{BTreeSet, HashMap};

/// Faces that point at most this many degrees apart count as the same direction.
const SAME_DIRECTION: f32 = 2.0;
/// Largest difference between equal areas, as a part of the larger one.
const SAME_SIZE: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Adds everything that touches the selection.
    Grow,
    /// Takes the outermost elements away.
    Shrink,
    /// Adds everything that hangs together with the selection.
    Linked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Likeness {
    Direction,
    Size,
}

impl Reach {
    /// `elements` are the points of every point, edge or face that could be selected.
    fn apply(self, elements: &[Vec<u32>], points: usize, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let all = 0..elements.len();
        match self {
            Self::Grow => {
                let mut touched = vec![false; points];
                selected.iter().flat_map(|&e| &elements[e]).for_each(|&v| touched[v as usize] = true);
                all.filter(|&e| elements[e].iter().any(|&v| touched[v as usize])).collect()
            }
            // What is not selected grows instead.
            Self::Shrink => {
                let others = all.filter(|e| !selected.contains(e)).collect();
                let others = Self::Grow.apply(elements, points, &others);
                selected.difference(&others).copied().collect()
            }
            Self::Linked => {
                let mut parent: Vec<u32> = (0..points as u32).collect();
                for element in elements {
                    for pair in element.windows(2) {
                        let (a, b) = (find(&mut parent, pair[0]), find(&mut parent, pair[1]));
                        parent[a as usize] = b;
                    }
                }
                let first = |parent: &mut Vec<u32>, e: usize| elements[e].first().map(|&v| find(parent, v));
                let wanted: BTreeSet<_> = selected.iter().filter_map(|&e| first(&mut parent, e)).collect();
                all.filter(|&e| first(&mut parent, e).is_some_and(|p| wanted.contains(&p))).collect()
            }
        }
    }

    pub fn faces(self, mesh: &Mesh, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let elements: Vec<_> = mesh.faces.iter().map(|f| f.verts.to_vec()).collect();
        self.apply(&elements, mesh.positions.len(), selected)
    }

    /// `edges` are all edges of the mesh.
    pub fn edges(self, mesh: &Mesh, edges: &[(u32, u32)], selected: &BTreeSet<(u32, u32)>) -> BTreeSet<(u32, u32)> {
        let elements: Vec<_> = edges.iter().map(|&(a, b)| vec![a, b]).collect();
        let chosen = (0..edges.len()).filter(|&e| selected.contains(&edges[e])).collect();
        self.apply(&elements, mesh.positions.len(), &chosen).into_iter().map(|e| edges[e]).collect()
    }

    /// Points are neighbors when they belong to the same face.
    pub fn verts(self, mesh: &Mesh, selected: &BTreeSet<u32>) -> BTreeSet<u32> {
        let has = |v: &u32| selected.contains(v);
        let faces = |is: &dyn Fn(&[u32]) -> bool| -> BTreeSet<u32> {
            mesh.faces.iter().filter(|f| is(&f.verts)).flat_map(|f| f.verts.iter().copied()).collect()
        };
        match self {
            Self::Grow => faces(&|verts| verts.iter().any(has)).union(selected).copied().collect(),
            Self::Shrink => selected.difference(&faces(&|verts| !verts.iter().all(has))).copied().collect(),
            Self::Linked => {
                let touched = (0..mesh.faces.len()).filter(|&f| mesh.faces[f].verts.iter().any(has)).collect();
                let linked = self.faces(mesh, &touched);
                let found = linked.into_iter().flat_map(|f| mesh.faces[f].verts.iter().copied());
                found.chain(selected.iter().copied()).collect()
            }
        }
    }
}

fn find(parent: &mut [u32], mut v: u32) -> u32 {
    while parent[v as usize] != v {
        parent[v as usize] = parent[parent[v as usize] as usize];
        v = parent[v as usize];
    }
    v
}

/// Directions that count as the same lie in cells next to each other.
fn cell(normal: Vec3) -> IVec3 {
    const SIZE: f32 = 0.035;
    (normal / SIZE).floor().as_ivec3()
}

impl Likeness {
    /// Adds the faces that are like one of the selected ones.
    pub fn faces(self, mesh: &Mesh, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        match self {
            Self::Direction => {
                let limit = SAME_DIRECTION.to_radians().cos();
                let mut wanted: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
                for normal in selected.iter().map(|&f| mesh.face_normal(f)) {
                    let near = wanted.entry(cell(normal)).or_default();
                    // One of each is enough, so that large selections stay fast.
                    if !near.iter().any(|w| normal.dot(*w) > 0.999_99) {
                        near.push(normal);
                    }
                }
                let steps: Vec<IVec3> = (0..27).map(|i| IVec3::new(i % 3, i / 3 % 3, i / 9) - 1).collect();
                let is_like = |&f: &usize| {
                    let normal = mesh.face_normal(f);
                    let at = cell(normal);
                    let mut near = steps.iter().filter_map(|&step| wanted.get(&(at + step))).flatten();
                    selected.contains(&f) || near.any(|w| normal.dot(*w) >= limit)
                };
                (0..mesh.faces.len()).filter(is_like).collect()
            }
            Self::Size => {
                let area = |f: usize| mesh.area_vector(&mesh.faces[f].verts).length();
                let mut wanted: Vec<f32> = selected.iter().map(|&f| area(f)).collect();
                wanted.sort_by(f32::total_cmp);
                let is_like = |&f: &usize| {
                    let own = area(f);
                    let next = wanted.partition_point(|w| *w < own);
                    let near = [next.checked_sub(1), Some(next)].into_iter().flatten().filter_map(|i| wanted.get(i));
                    let is_near = |w: &f32| (w - own).abs() <= w.max(own) * SAME_SIZE;
                    selected.contains(&f) || near.into_iter().any(is_near)
                };
                (0..mesh.faces.len()).filter(is_like).collect()
            }
        }
    }
}
