//! FBX files with the habits of Mixamo, Maya, 3ds Max and Blender.

mod common;

use common::models::shown;
use common::reading::*;
use common::records::*;
use glam::{Vec3, vec3};
use polyonga_core::Stance;

const CORNERS: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// Objects with what they are tied to.
type Parts = (Vec<Record>, Vec<(i64, i64, &'static str)>);

/// A file of these records in front, and then objects and their ties.
fn write(front: Vec<Record>, parts: Vec<Parts>) -> Vec<u8> {
    let (mut objects, mut ties) = (Vec::new(), Vec::new());
    for (more, pairs) in parts {
        objects.extend(more);
        ties.extend(pairs.iter().map(|t| tie(t.0, t.1, t.2)));
    }
    let records: Vec<Record> = front.into_iter().chain(body(objects, ties)).collect();
    Form { version: 7700, is_packed: true }.file(&records)
}

/// Settings of a file with the length of its units in centimeters.
fn unit(centimeters: f64) -> Record {
    global(&[("UnitScaleFactor", &[centimeters])])
}

/// A clip (70) of a second that turns an object by a right angle.
fn turn(object_id: i64, second: i64) -> Parts {
    let keys = vec![longs("KeyTime", &[0, second]), reals("KeyValueFloat", &[0.0, 90.0])];
    let objects = vec![
        named("AnimationStack", 70, "mixamo.com", "", vec![]),
        object("AnimationLayer", 71, "", vec![]),
        object("AnimationCurveNode", 72, "", vec![]),
        object("AnimationCurve", 73, "", keys),
    ];
    (objects, vec![(71, 70, ""), (72, 71, ""), (72, object_id, "Lcl Rotation"), (73, 72, "d|Z")])
}

#[test]
fn all_versions_are_read() {
    for version in [7100, 7200, 7300, 7400, 7500, 7700] {
        for is_packed in [false, true] {
            let objects = vec![object("Model", 1, "Mesh", vec![]), triangle(2, CORNERS, vec![])];
            let [objects, ties] = body(objects, vec![tie(1, 0, ""), tie(2, 1, "")]);
            let bytes = Form { version, is_packed }.file(&[unit(100.0), objects, ties]);
            let triangles = shown(&read(&bytes).unwrap().doc, Stance::Own);
            assert!(triangles.len() == 1 && has_corner(&triangles, Vec3::X), "{version} {is_packed}");
            for end in 0..bytes.len() {
                _ = read(&bytes[..end]);
            }
        }
    }
}

/// A skeleton of Mixamo in centimeters: hips (1), spine (2), head (3) and its end (4).
fn mixamo() -> Parts {
    let bone = |id, name: &str, y: f64| {
        let place = settings(&[("Lcl Translation", &[0.0, y, 0.0])]);
        named("Model", id, &format!("mixamorig:{name}"), "LimbNode", vec![place])
    };
    let objects =
        vec![bone(1, "Hips", 100.0), bone(2, "Spine", 20.0), bone(3, "Head", 30.0), bone(4, "HeadTop_End", 20.0)];
    (objects, vec![(1, 0, ""), (2, 1, ""), (3, 2, ""), (4, 3, "")])
}

#[test]
fn skeletons_of_mixamo_need_no_skin() {
    // Every file has a take with nothing in it.
    let empty = (vec![named("AnimationStack", 60, "Take 001", "", vec![])], vec![]);
    let copy = read(&write(vec![unit(1.0)], vec![mixamo(), empty, turn(2, SECOND as i64)])).unwrap();
    assert!(copy.notes.iter().any(|n| n.contains("only a skeleton")), "{:?}", copy.notes);
    let rig = rig(&copy);
    let names: Vec<&str> = rig.bones().iter().map(|b| b.name.as_str()).collect();
    assert!(names.len() == 3 && names[0].ends_with("Hips") && names[2].ends_with("Head"), "{names:?}");
    let clips: Vec<(&str, u32)> = rig.clips().iter().map(|c| (c.name.as_str(), c.length)).collect();
    assert_eq!(clips, [("mixamo.com", 30)]);
    // The top of the head, before and after the turn.
    assert!(has_corner(&posed(&copy, 0.0), vec3(0.0, 1.7, 0.0)), "{:?}", posed(&copy, 0.0));
    assert!(has_corner(&posed(&copy, 30.0), vec3(-0.5, 1.2, 0.0)), "{:?}", posed(&copy, 30.0));
}

#[test]
fn shapes_follow_the_bones_that_hold_them() {
    let small = triangle(11, CORNERS.map(|c| c.map(|n| n * 10.0)), vec![]);
    let hat = (vec![object("Model", 10, "Mesh", vec![]), small], vec![(10, 3, ""), (11, 10, "")]);
    let copy = read(&write(vec![unit(1.0)], vec![mixamo(), hat, turn(3, SECOND as i64)])).unwrap();
    assert!(copy.notes.is_empty(), "{:?}", copy.notes);
    assert!(has_corner(&posed(&copy, 0.0), vec3(0.1, 1.5, 0.0)), "{:?}", posed(&copy, 0.0));
    assert!(has_corner(&posed(&copy, 30.0), vec3(0.0, 1.6, 0.0)), "{:?}", posed(&copy, 30.0));
}

#[test]
fn units_and_axes_of_every_program_become_ours() {
    let corner = |centimeters: f64, axes: &[(&str, i64)], place: &[(&str, &[f64])], at: [f64; 3]| {
        let mut global = unit(centimeters);
        global.2[0].2.extend(choices(axes).2);
        let objects = vec![
            object("Model", 1, "Mesh", vec![settings(place)]),
            triangle(2, [[0.0; 3], at, [1.0, 1.0, 1.0]], vec![]),
        ];
        shown(&read(&write(vec![global], vec![(objects, vec![(1, 0, ""), (2, 1, "")])])).unwrap().doc, Stance::Own)
    };
    // Maya counts in centimeters, and Blender scales every object.
    assert!(has_corner(&corner(1.0, &[], &[], [200.0, 0.0, 0.0]), Vec3::X * 2.0));
    assert!(has_corner(&corner(1.0, &[], &[("Lcl Scaling", &[100.0; 3])], [2.0, 0.0, 0.0]), Vec3::X * 2.0));
    assert!(has_corner(&corner(100.0, &[], &[("Lcl Scaling", &[0.01; 3])], [200.0, 0.0, 0.0]), Vec3::X * 2.0));
    // Inches of 3ds Max, whose up is z.
    let max = [("UpAxis", 2), ("UpAxisSign", 1), ("FrontAxis", 1), ("FrontAxisSign", -1), ("CoordAxis", 0)];
    let triangles = corner(2.54, &max, &[], [10.0, -20.0, 30.0]);
    assert!(has_corner(&triangles, vec3(0.254, 0.762, 0.508)), "{triangles:?}");
    // It also moves shapes away from their middle.
    let away: &[(&str, &[f64])] =
        &[("GeometricTranslation", &[0.0, 0.0, 5.0]), ("GeometricRotation", &[90.0, 0.0, 0.0])];
    let triangles = corner(100.0, &max, away, [0.0, 2.0, 0.0]);
    assert!(has_corner(&triangles, vec3(0.0, 7.0, 0.0)), "{triangles:?}");
}

/// A skin (20) of one triangle on a bone (1) that stands at y = 1, and its cluster (21).
fn skinned(cluster: Record, place: &[(&str, &[f64])]) -> Parts {
    let bone = vec![settings(&[("Lcl Translation", &[0.0, 1.0, 0.0])])];
    let objects = vec![
        named("Model", 1, "hero:hips", "LimbNode", bone),
        object("Model", 10, "Mesh", vec![settings(place)]),
        triangle(11, CORNERS, vec![]),
        object("Deformer", 20, "Skin", vec![]),
        cluster,
    ];
    (objects, vec![(1, 0, ""), (10, 0, ""), (11, 10, ""), (20, 11, ""), (21, 20, ""), (1, 21, "")])
}

/// A cluster with points that do not exist as well.
fn usual() -> Record {
    cluster(21, &[0, 1, 2, 77, -1], moved(0.0, -1.0, 0.0), moved(0.0, 1.0, 0.0))
}

#[test]
fn skins_can_lack_their_places() {
    let end = |cluster: Record, place: &[(&str, &[f64])]| {
        let bytes = write(vec![unit(100.0)], vec![skinned(cluster, place), turn(1, SECOND as i64)]);
        posed(&read(&bytes).unwrap(), 30.0)
    };
    // A corner at (1, 0, 0) turns around (0, 1, 0), with and without the matrices.
    for count in [4, 3, 2] {
        let mut short = usual();
        short.2.truncate(count);
        let found = end(short, &[]);
        assert!(has_corner(&found, vec3(1.0, 2.0, 0.0)), "{count}: {found:?}");
    }
    // The shape is moved inside of its object, which the bones have to know.
    let found = end(usual(), &[("GeometricTranslation", &[1.0, 0.0, 0.0])]);
    assert!(has_corner(&found, vec3(1.0, 3.0, 0.0)), "{found:?}");
}

#[test]
fn newer_files_count_time_in_another_way() {
    let clock = |which: Option<i64>, version: i64| {
        let one = |w| Record("OtherFlags", vec![], vec![Record("TCDefinition", vec![long(w)], vec![])]);
        let version = Record("FBXVersion", vec![long(version)], vec![]);
        Record("FBXHeaderExtension", vec![], which.map(one).into_iter().chain([version]).collect())
    };
    for (head, second) in [
        (clock(None, 7700), SECOND as i64),
        (clock(Some(127), 7700), SECOND as i64),
        (clock(Some(0), 7700), 141_120_000),
        (clock(None, 8000), 141_120_000),
    ] {
        let copy = read(&write(vec![head, unit(100.0)], vec![skinned(usual(), &[]), turn(1, second)])).unwrap();
        assert_eq!(rig(&copy).clips()[0].length, 30);
    }
}

#[test]
fn bones_of_maya_ignore_the_size_above() {
    let child = |inherit: i64| {
        let mut place = settings(&[("Lcl Translation", &[1.0, 0.0, 0.0])]);
        place.2.extend(choices(&[("InheritType", inherit)]).2);
        let objects = vec![
            object("Model", 1, "Null", vec![settings(&[("Lcl Scaling", &[3.0, 3.0, 3.0])])]),
            object("Model", 2, "Mesh", vec![place]),
            triangle(3, CORNERS, vec![]),
        ];
        let bytes = write(vec![unit(100.0)], vec![(objects, vec![(1, 0, ""), (2, 1, ""), (3, 2, "")])]);
        shown(&read(&bytes).unwrap().doc, Stance::Own)
    };
    assert!(has_corner(&child(1), vec3(6.0, 0.0, 0.0)));
    assert!(has_corner(&child(2), vec3(4.0, 0.0, 0.0)), "{:?}", child(2));
}

#[test]
fn lines_do_not_hide_a_surface() {
    let empty = vec![reals("Vertices", CORNERS.as_flattened()), longs("PolygonVertexIndex", &[])];
    let objects = vec![
        object("Model", 1, "Mesh", vec![]),
        object("Geometry", 2, "Line", vec![]),
        triangle(3, CORNERS, vec![]),
        object("Geometry", 4, "Mesh", empty),
        object("Model", 5, "Mesh", vec![]),
    ];
    let ties = vec![(1, 0, ""), (2, 1, ""), (3, 1, ""), (5, 0, ""), (4, 5, "")];
    assert_eq!(shown(&read(&write(vec![unit(100.0)], vec![(objects, ties)])).unwrap().doc, Stance::Own).len(), 1);
}
