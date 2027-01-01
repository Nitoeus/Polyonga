//! Reads files and looks at what comes out.

use super::models::shown;
use glam::Vec3;
use polyonga_core::{Rig, Stance};
use polyonga_export::{Imported, fbx_import};
use std::sync::Arc;
use std::time::Instant;

pub fn read(bytes: &[u8]) -> Result<Imported, String> {
    let start = Instant::now();
    let out = fbx_import::read(bytes, "x", None);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    out
}

pub fn has_corner(triangles: &[[Vec3; 3]], wanted: Vec3) -> bool {
    triangles.iter().flatten().any(|p| p.distance(wanted) < 1e-3)
}

pub fn rig(copy: &Imported) -> Arc<Rig> {
    copy.doc.objects().iter().find_map(|o| o.rig.clone()).unwrap()
}

pub fn posed(copy: &Imported, frame: f32) -> Vec<[Vec3; 3]> {
    let rig = rig(copy);
    shown(&copy.doc, Stance::As(Arc::new(rig.at_frame(&rig.clips()[0], frame))))
}
