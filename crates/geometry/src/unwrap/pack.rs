//! Places rectangles on a square without covering each other.

use glam::Vec2;

/// Tries to find the largest scale. Less for many pieces, where each try takes longer.
const TRIES: usize = 24;
const MANY: usize = 3000;

/// Scale for all rectangles and the lower left corner of each one, inside of (0, 0) to
/// (1, 1). Half of the gap also stays free along the border, because pictures repeat.
pub fn pack(sizes: &[Vec2], gap: Vec2) -> (f32, Vec<Vec2>) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|&a, &b| sizes[b].y.total_cmp(&sizes[a].y).then(sizes[b].x.total_cmp(&sizes[a].x)));
    let widest = sizes.iter().map(|s| s.max_element()).fold(0.0, f32::max);
    if widest <= 0.0 {
        return (1.0, vec![Vec2::splat(0.5); sizes.len()]);
    }
    let area: f32 = sizes.iter().map(|s| s.x * s.y).sum();
    let mut gap = gap.clamp(Vec2::ZERO, Vec2::splat(0.25));
    loop {
        // Nothing can be larger than the square or cover more than all of it.
        let mut high = (1.0 / widest).min(1.0 / area.max(f32::MIN_POSITIVE).sqrt());
        let mut low = 0.0;
        let mut best = None;
        let mut scale = high;
        for _ in 0..if sizes.len() > MANY { TRIES / 3 } else { TRIES } {
            match place(sizes, &order, scale, gap) {
                Some(places) => (low, best) = (scale, Some((scale, places))),
                None => high = scale,
            }
            if low == high {
                break;
            }
            scale = if best.is_some() { (low + high) * 0.5 } else { scale * 0.7 };
        }
        match best {
            Some(best) => return best,
            // Too many pieces for this gap.
            None => gap = if gap.max_element() > 1e-6 { gap * 0.5 } else { Vec2::ZERO },
        }
    }
}

/// Part of the upper outline of everything that was placed.
#[derive(Clone, Copy)]
struct Step {
    x: f32,
    y: f32,
    width: f32,
}

fn place(sizes: &[Vec2], order: &[usize], scale: f32, gap: Vec2) -> Option<Vec<Vec2>> {
    let mut outline = vec![Step { x: 0.0, y: 0.0, width: 1.0 }];
    let mut places = vec![Vec2::ZERO; sizes.len()];
    for &i in order {
        let size = sizes[i] * scale + gap;
        let fits = (0..outline.len()).filter_map(|s| Some((s, height(&outline, s, size)?)));
        let (at, y) = fits.min_by(|a, b| a.1.total_cmp(&b.1))?;
        let x = outline[at].x;
        places[i] = Vec2::new(x, y) + gap * 0.5;
        raise(&mut outline, at, Step { x, y: y + size.y, width: size.x });
    }
    Some(places)
}

/// Height at which a rectangle rests when its left side is at the start of a step.
fn height(outline: &[Step], at: usize, size: Vec2) -> Option<f32> {
    const ROUNDING: f32 = 1e-6;
    if outline[at].x + size.x > 1.0 + ROUNDING {
        return None;
    }
    let mut y = 0.0f32;
    let mut left = size.x;
    for step in &outline[at..] {
        y = y.max(step.y);
        left -= step.width;
        if left <= ROUNDING {
            break;
        }
    }
    (y + size.y <= 1.0 + ROUNDING).then_some(y)
}

fn raise(outline: &mut Vec<Step>, at: usize, new: Step) {
    let end = new.x + new.width;
    outline.insert(at, new);
    let next = at + 1;
    while let Some(step) = outline.get_mut(next) {
        let covered = end - step.x;
        if covered <= 0.0 {
            break;
        }
        if covered < step.width {
            step.x += covered;
            step.width -= covered;
            break;
        }
        outline.remove(next);
    }
}
