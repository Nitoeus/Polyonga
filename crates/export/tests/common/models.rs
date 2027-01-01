//! Models with skeletons, and what the editor shows of them.

use super::File;
use super::fbx::Fbx;
use glam::{Vec3, vec3};
use polyonga_core::geometry::rig::fit::Template;
use polyonga_core::geometry::triangulate::triangulate;
use polyonga_core::library::Library;
use polyonga_core::{Document, Evaluator, Lang, ObjectId, Stance, Starter, Transform};
use polyonga_export::{Options, Selection, fbx, glb};

/// A person with all ready movements, turned, moved and sized by `scale`.
pub fn person(scale: Vec3) -> (Document, ObjectId) {
    let library = Library::load_from("does-not-exist".into());
    let mut doc = Document::default();
    let root = doc.add_part(library.find("characters/person").unwrap(), Vec3::ZERO, Lang::En).unwrap();
    let place = Transform { position: vec3(2.0, 0.5, -1.0), rotation: vec3(10.0, 70.0, 0.0), scale };
    doc.set_transform(root, place).unwrap();
    doc.add_rig(&[root], Template::Person, "model", &mut Evaluator::default()).unwrap();
    let unit = doc.rig_space(root).unit;
    doc.edit_rig(root, |rig| {
        Starter::ALL.into_iter().try_for_each(|starter| rig.add_starter(starter, starter.kind(), unit))
    })
    .unwrap();
    (doc, root)
}

pub fn file(doc: &Document, options: Options) -> File {
    File::new(&glb::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap())
}

pub fn fbx_file(doc: &Document, options: Options) -> Fbx {
    Fbx::new(&fbx::encode(doc, &Selection::new(doc, None).unwrap(), options).unwrap())
}

/// The triangles that the editor shows. Files with a skeleton are cut into triangles at rest.
pub fn shown(doc: &Document, stance: Stance) -> Vec<[Vec3; 3]> {
    let is_plain = stance == Stance::Own;
    let mut out = Vec::new();
    for part in Evaluator::default().scene_with(doc, |_| stance.clone()).iter().filter(|i| !i.is_operand) {
        let mesh = &part.mesh.mesh;
        let cut = part.mesh.rest.as_ref().filter(|_| !is_plain).map_or(mesh, |rest| &rest.mesh);
        for triangle in cut.faces.iter().flat_map(|f| triangulate(cut, &f.verts)) {
            let [a, b, c] = triangle.map(|v| part.world.transform_point3(mesh.positions[v as usize]));
            out.push(if part.world.determinant() < 0.0 { [a, c, b] } else { [a, b, c] });
        }
    }
    out
}

/// Every triangle has to be at the same place, facing the same way.
pub fn compare(file: &File, moment: Option<(&str, f32)>, wanted: &[[Vec3; 3]], allowed: f32) {
    compare_triangles(&file.triangles(moment), moment, wanted, allowed);
}

pub fn compare_triangles(found: &[([Vec3; 3], Vec3)], moment: Option<(&str, f32)>, wanted: &[[Vec3; 3]], allowed: f32) {
    assert_eq!(found.len(), wanted.len());
    let center = |t: &[Vec3; 3]| (t[0] + t[1] + t[2]) / 3.0;
    for (triangle, normal) in found {
        let miss = |w: &[Vec3; 3]| {
            let turned = [[0, 1, 2], [1, 2, 0], [2, 0, 1]];
            let off = |order: [usize; 3]| (0..3).map(|i| triangle[i].distance(w[order[i]])).fold(0.0, f32::max);
            turned.into_iter().map(off).fold(f32::MAX, f32::min)
        };
        let near = wanted.iter().filter(|w| center(w).distance(center(triangle)) < allowed);
        let miss = near.map(miss).fold(f32::MAX, f32::min);
        assert!(miss < allowed, "{moment:?}: a triangle at {} is off by {miss}", center(triangle));
        if moment.is_none() {
            let side = (triangle[1] - triangle[0]).cross(triangle[2] - triangle[0]);
            assert!(side.length() < 1e-7 || side.dot(*normal) > 0.0, "a triangle is seen from behind");
        }
    }
}
