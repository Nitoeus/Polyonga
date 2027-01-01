//! Faint copies next to the model.

use glam::{Mat4, Vec3};
use polyonga_core::geometry::Shape;
use polyonga_core::{Document, Evaluator, Instance, Object};
use polyonga_render::{Backdrop, Camera, Frame, Ghost, Light, headless};

const SIZE: usize = 65;

#[test]
fn ghosts_are_faint_and_stay_behind_the_model() {
    let mut doc = Document::default();
    let mut object = Object::new("box", Some(Shape::Box(Default::default())));
    object.colors = vec![doc.palette.resolve("red").unwrap()];
    doc.add(object).unwrap();
    let scene = Evaluator::default().scene(&doc);
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let mut renderer = runtime.block_on(headless::renderer()).unwrap();
    let camera = Camera { yaw: 0.0, pitch: 0.0, target: Vec3::Y * 0.5, distance: 6.0, ..Default::default() };
    let mut image = |offsets: &[(Vec3, f32)]| {
        let ghost = |&(offset, flip): &(Vec3, f32)| Ghost {
            instance: Instance {
                world: Mat4::from_translation(offset) * Mat4::from_scale(Vec3::new(flip, 1.0, 1.0)) * scene[0].world,
                ..scene[0].clone()
            },
            color: [0.0, 0.0, 1.0, 0.4],
        };
        let ghosts: Vec<Ghost> = offsets.iter().map(ghost).collect();
        let frame = Frame {
            camera,
            instances: &scene,
            palette: &doc.palette,
            backdrop: Backdrop::TRANSPARENT,
            light: Light::Day,
            fill: 0.0,
            lines: &[],
            lines_on_top: &[],
            ghosts: &ghosts,
            sheets: &[],
            pixels_per_point: 1.0,
        };
        renderer.render_image([SIZE as u32; 2], &frame).unwrap()
    };
    let at = |pixels: &[u8], x: usize| -> [u8; 4] { pixels[(32 * SIZE + x) * 4..][..4].try_into().unwrap() };
    let plain = image(&[]);
    // One copy at the same place, one to the right and a mirrored one to the left.
    let ghosts = image(&[(Vec3::ZERO, 1.0), (Vec3::X * 1.3, 1.0), (Vec3::NEG_X * 1.3, -1.0)]);
    assert_eq!(at(&plain, 32), at(&ghosts, 32), "the model hides its own copy");
    let side = |x: usize| at(&ghosts, x);
    let (left, right) = ((0..20).rev().find(|&x| side(x)[3] > 0), (45..SIZE).find(|&x| side(x)[3] > 0));
    for x in [left.expect("a mirrored copy") - 2, right.expect("a copy") + 2] {
        let [r, _, b, a] = side(x);
        assert_eq!(at(&plain, x)[3], 0);
        assert!((40..=110).contains(&a) && b > r, "{:?} at {x}", side(x));
    }
}
