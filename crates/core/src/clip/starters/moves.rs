//! The poses of the ready movements.

use super::{Arm, Easing, Leg, Moment};

/// A step cycle of one side in eight moments: the foot lands, takes the weight, passes
/// below the body, and pushes off; then it swings to the front again. The other side is
/// half a cycle later.
struct Cycle {
    frames: [u32; 8],
    legs: [(f32, f32, f32); 8],
    arms: [(f32, f32); 8],
    lean: f32,
    twist: f32,
    lift: [f32; 8],
}

impl Cycle {
    fn moments(&self) -> Vec<Moment> {
        let leg = |i: usize| {
            let (hip, knee, toes) = self.legs[i % 8];
            Leg { hip, knee, toes }
        };
        let arm = |i: usize| {
            let (swing, elbow) = self.arms[i % 8];
            Arm { swing, elbow }
        };
        let moment = |i: usize| Moment {
            frame: self.frames[i],
            lean: self.lean,
            twist: self.twist * (i as f32 * std::f32::consts::FRAC_PI_4).cos(),
            lift: self.lift[i],
            legs: [leg(i), leg(i + 4)],
            arms: [arm(i), arm(i + 4)],
            easing: Easing::Smooth,
        };
        (0..8).map(moment).collect()
    }
}

pub fn walk() -> Vec<Moment> {
    Cycle {
        frames: [0, 4, 8, 12, 16, 20, 24, 28],
        legs: [
            (25.0, 4.0, 14.0),
            (19.0, 16.0, 0.0),
            (3.0, 6.0, 0.0),
            (-11.0, 5.0, 0.0),
            (-23.0, 8.0, -18.0),
            (-12.0, 40.0, -45.0),
            (14.0, 54.0, -22.0),
            (28.0, 27.0, 4.0),
        ],
        arms: [
            (-22.0, 8.0),
            (-17.0, 9.0),
            (-3.0, 12.0),
            (12.0, 18.0),
            (20.0, 24.0),
            (17.0, 23.0),
            (3.0, 17.0),
            (-13.0, 11.0),
        ],
        lean: 4.0,
        twist: 5.0,
        lift: [0.0; 8],
    }
    .moments()
}

pub fn run() -> Vec<Moment> {
    Cycle {
        frames: [0, 3, 5, 8, 10, 13, 15, 18],
        legs: [
            (30.0, 22.0, 5.0),
            (10.0, 38.0, 0.0),
            (-16.0, 18.0, -22.0),
            (-28.0, 34.0, -60.0),
            (-12.0, 84.0, -80.0),
            (17.0, 100.0, -58.0),
            (45.0, 82.0, -20.0),
            (46.0, 44.0, 4.0),
        ],
        arms: [
            (-38.0, 75.0),
            (-18.0, 82.0),
            (10.0, 92.0),
            (30.0, 100.0),
            (36.0, 98.0),
            (18.0, 90.0),
            (-10.0, 80.0),
            (-32.0, 74.0),
        ],
        lean: 12.0,
        twist: 8.0,
        // Both feet are in the air after each push.
        lift: [0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 0.1],
    }
    .moments()
}

/// Both sides do the same.
fn both(frame: u32, lean: f32, leg: (f32, f32, f32), arm: (f32, f32)) -> Moment {
    let leg = Leg { hip: leg.0, knee: leg.1, toes: leg.2 };
    let arm = Arm { swing: arm.0, elbow: arm.1 };
    Moment { frame, lean, legs: [leg; 2], arms: [arm; 2], ..Moment::default() }
}

/// Breathes in and out.
pub fn idle() -> Vec<Moment> {
    let moment = |(frame, out): (u32, f32)| {
        both(frame, 1.0 + 5.0 * out, (2.0 + 11.0 * out, 4.0 + 22.0 * out, 0.0), (5.0 * out, 8.0 + 9.0 * out))
    };
    [(0, 0.0), (15, 0.5), (30, 1.0), (45, 0.5)].map(moment).to_vec()
}

pub fn jump() -> Vec<Moment> {
    // Rising gets slower and falling gets faster, as in a throw.
    let rising = Moment { easing: Easing::SlowDown, ..both(11, 6.0, (-4.0, 5.0, -38.0), (105.0, 20.0)) };
    let highest = Moment { easing: Easing::SpeedUp, lift: 0.6, ..both(17, 10.0, (34.0, 60.0, -18.0), (120.0, 25.0)) };
    vec![
        both(0, 1.0, (2.0, 4.0, 0.0), (0.0, 8.0)),
        both(7, 32.0, (52.0, 92.0, 0.0), (-45.0, 15.0)),
        rising,
        highest,
        both(23, 8.0, (16.0, 24.0, -10.0), (70.0, 25.0)),
        both(27, 28.0, (48.0, 86.0, 0.0), (15.0, 30.0)),
        both(36, 1.0, (2.0, 4.0, 0.0), (0.0, 8.0)),
    ]
}
