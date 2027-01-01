//! Clips. Angles change in straight ways between keys, so the curves are measured at every
//! frame, and keys that change nothing are left out again.

use super::morph::Channel;
use super::node::Node;
use super::place::{CENTIMETERS, angles_near, from_angles};
use super::{Scene, Spot, setting};
use crate::curve::{Curve, TURN_ERROR, needed, shift_error};
use crate::skeleton::{Skeleton, moved_bones, shifted_bones};
use glam::DVec3;
use polyonga_core::Clip;

/// Parts of a second that files count in.
const SECOND: f64 = 46_186_158_000.0;
/// Straight ways between the keys, and what programs write next to that.
const STRAIGHT: i32 = 1 << 2 | 1 << 8 | 1 << 13 | 1 << 14;
/// Slopes at a key, which nobody uses for straight ways.
const SLOPES: [f32; 4] = [0.0, 0.0, 9.419_963e-30, 0.0];
const DIRECTIONS: [&str; 3] = ["d|X", "d|Y", "d|Z"];

impl Scene {
    pub(super) fn clips(&mut self, skeleton: &Skeleton, bones: &[Spot], channels: &[Channel], model: &str) {
        let (moved, shifted) = (moved_bones(skeleton.rig), shifted_bones(skeleton.rig));
        if moved.is_empty() && skeleton.rig.shapes().is_empty() {
            return;
        }
        for clip in skeleton.rig.clips() {
            let name = self.names.take_clip(clip, model);
            let end = moment(clip.length as f32, clip);
            let times = [("LocalStart", 0), ("LocalStop", end), ("ReferenceStart", 0), ("ReferenceStop", end)];
            let stack = self.add(|id| {
                Node::object("AnimationStack", id, &name, "AnimStack", "")
                    .settings(times.map(|(name, time)| setting::time(name, time)))
            });
            let layer = self.add(|id| Node::object("AnimationLayer", id, "BaseLayer", "AnimLayer", ""));
            self.link(layer, stack);
            self.clips.push((name, end));
            self.rate = self.rate.max(clip.rate);
            for (i, bone) in skeleton.rig.bones().iter().enumerate().filter(|(_, b)| moved.contains(&b.id)) {
                let (turns, shifts) = skeleton.measure(clip, bone.id);
                let mut last = DVec3::ZERO;
                let turns: Curve<DVec3> = turns
                    .into_iter()
                    .map(|(frame, turn)| {
                        last = angles_near(turn.as_dquat().normalize(), last);
                        (frame, last)
                    })
                    .collect();
                let angles = |k: usize| (turns[k].0, turns[k].1.to_array());
                let kept: Curve<[f64; 3]> = needed(&turns, turn_error).into_iter().map(angles).collect();
                self.curves(clip, layer, bones[i].id, ["R", "Lcl Rotation"], DIRECTIONS, &kept);
                if shifted.contains(&bone.id) {
                    let step = skeleton.step(i);
                    let place = |k: usize| (shifts[k].0, ((step + shifts[k].1).as_dvec3() * CENTIMETERS).to_array());
                    let kept: Curve<[f64; 3]> = needed(&shifts, shift_error).into_iter().map(place).collect();
                    self.curves(clip, layer, bones[i].id, ["T", "Lcl Translation"], DIRECTIONS, &kept);
                }
            }
            self.form_curves(skeleton, clip, layer, channels);
        }
    }

    /// One curve for every part of a setting of an object.
    pub(super) fn curves<const N: usize>(
        &mut self,
        clip: &Clip,
        layer: i64,
        object: i64,
        [name, target]: [&str; 2],
        parts: [&str; N],
        keys: &Curve<[f64; N]>,
    ) {
        let first = keys[0].1.map(|n| n as f32);
        let node = self.add(|id| {
            let starts = parts.into_iter().zip(first).map(|(part, value)| setting::number(part, value));
            Node::object("AnimationCurveNode", id, name, "AnimCurveNode", "").settings(starts)
        });
        self.link(node, layer);
        self.link_to(node, object, target);
        let times: Vec<i64> = keys.iter().map(|k| moment(k.0, clip)).collect();
        for (i, part) in parts.into_iter().enumerate() {
            let values: Vec<f32> = keys.iter().map(|k| k.1[i] as f32).collect();
            let curve = self.add(|id| {
                Node::object("AnimationCurve", id, "", "AnimCurve", "").with([
                    Node::of("Default", f64::from(values[0])),
                    Node::of("KeyVer", 4008),
                    Node::of("KeyTime", times.clone()),
                    Node::of("KeyValueFloat", values),
                    Node::of("KeyAttrFlags", vec![STRAIGHT]),
                    Node::of("KeyAttrDataFloat", SLOPES.to_vec()),
                    Node::of("KeyAttrRefCount", vec![keys.len() as i32]),
                ])
            });
            self.link_to(curve, node, part);
        }
    }
}

fn moment(frame: f32, clip: &Clip) -> i64 {
    (f64::from(frame) / f64::from(clip.rate) * SECOND).round() as i64
}

/// How far straight ways between angles lead away from a rotation.
fn turn_error([a, b]: [DVec3; 2], part: f32, wanted: DVec3) -> f32 {
    let found = from_angles(a.lerp(b, f64::from(part)));
    found.angle_between(from_angles(wanted)) as f32 / TURN_ERROR
}
