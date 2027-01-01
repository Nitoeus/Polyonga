//! A number that changes with the time.

use super::record::Record;

const CONSTANT: i64 = 1 << 1;
const CUBIC: i64 = 1 << 3;
/// For keys that hold their value: the next one already counts.
const NEXT: i64 = 1 << 8;
/// For curved ways: the slopes follow from the keys around, unless they are given.
const AUTO: i64 = 1 << 8 | 1 << 9;
const GIVEN: i64 = 1 << 10;
/// Automatic slopes stay flat next to an equal value, and with the second one also at the
/// highest and lowest values.
const CLAMPED: i64 = 1 << 12;
const PROGRESSIVE: i64 = 1 << 14;
const WEIGHTED: [i64; 2] = [1 << 24, 1 << 25];

/// Less than this is no time between two keys, in seconds.
const MOMENT: f64 = 2e-3;

pub struct Curve {
    /// In seconds.
    pub times: Vec<f64>,
    values: Vec<f64>,
    /// Kind of the way to the next key, with its numbers.
    ways: Vec<(i64, [f64; 4])>,
}

fn is_auto(kind: i64) -> bool {
    kind & AUTO != 0 && kind & GIVEN == 0
}

impl Curve {
    /// `None` for curves without usable keys. `second` is the length of one in the file.
    pub fn new(record: &Record, second: f64) -> Option<Self> {
        let times: Vec<f64> = record.wholes("KeyTime").iter().map(|&t| t as f64 / second).collect();
        let values = record.reals("KeyValueFloat").to_vec();
        let is_fine = !times.is_empty() && times.len() == values.len() && times.is_sorted();
        if !is_fine || values.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let (kinds, counts) = (record.wholes("KeyAttrFlags"), record.wholes("KeyAttrRefCount"));
        let numbers = record.reals("KeyAttrDataFloat").as_chunks::<4>().0;
        let mut ways = Vec::with_capacity(times.len());
        for (i, (&kind, &count)) in kinds.iter().zip(counts).enumerate() {
            let left = times.len() - ways.len();
            let way = (kind, numbers.get(i).copied().unwrap_or_default());
            ways.extend(std::iter::repeat_n(way, usize::try_from(count).unwrap_or(0).min(left)));
        }
        ways.resize(times.len(), (0, [0.0; 4]));
        Some(Self { times, values, ways })
    }

    /// Whether it jumps from key to key somewhere. Programs without keys that hold their value
    /// write two of them right behind each other.
    pub fn has_steps(&self) -> bool {
        self.ways.iter().any(|w| w.0 & CONSTANT != 0) || self.times.windows(2).any(|t| t[1] - t[0] < MOMENT)
    }

    /// Whether it always has one value.
    pub fn stays(&self, value: f64, error: f64) -> bool {
        let is_flat = |&(kind, [right, left, ..]): &(i64, [f64; 4])| {
            kind & CUBIC == 0 || is_auto(kind) || right == 0.0 && left == 0.0
        };
        self.values.iter().all(|v| (v - value).abs() < error) && self.ways.iter().all(is_flat)
    }

    /// Slope at a key that is not given.
    fn slope(&self, i: usize) -> f64 {
        let (from, to) = (i.saturating_sub(1), (i + 1).min(self.times.len() - 1));
        let time = self.times[to] - self.times[from];
        let [before, after] = [from, to].map(|k| self.values[k] - self.values[i]);
        let kind = self.ways[i].0;
        let is_level = kind & CLAMPED != 0 && (before.abs() < 1e-9 || after.abs() < 1e-9);
        if is_level || kind & PROGRESSIVE != 0 && before * after >= 0.0 {
            return 0.0;
        }
        if time > 0.0 { (self.values[to] - self.values[from]) / time } else { 0.0 }
    }

    pub fn at(&self, seconds: f64) -> f64 {
        let next = self.times.partition_point(|&t| t <= seconds);
        if next == 0 || next == self.times.len() {
            return self.values[next.saturating_sub(1)];
        }
        let i = next - 1;
        let (a, b) = (self.values[i], self.values[next]);
        let time = self.times[next] - self.times[i];
        let part = (seconds - self.times[i]) / time;
        let (kind, numbers) = self.ways[i];
        if kind & CONSTANT != 0 {
            return if kind & NEXT != 0 { b } else { a };
        }
        if kind & CUBIC == 0 {
            return a + (b - a) * part;
        }
        let slopes = if is_auto(kind) { [self.slope(i), self.slope(next)] } else { [numbers[0], numbers[1]] };
        // Both weights are packed into one number.
        let packed = (numbers[2] as f32).to_bits();
        let weight = |which: usize| {
            let own = f64::from(packed >> (16 * which) & 0xffff) / 9999.0;
            if kind & WEIGHTED[which] != 0 { own.clamp(0.0, 1.0) } else { 1.0 / 3.0 }
        };
        let (right, left) = (weight(0), weight(1));
        let along = |t: f64, [p, q, r, s]: [f64; 4]| {
            let u = 1.0 - t;
            u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s
        };
        let (mut low, mut high) = (0.0, 1.0);
        let mut t = part;
        for _ in 0..40 {
            let found = along(t, [0.0, right, 1.0 - left, 1.0]);
            if (found - part).abs() < 1e-9 {
                break;
            }
            if found < part {
                low = t
            } else {
                high = t
            }
            t = (low + high) * 0.5;
        }
        along(t, [a, a + slopes[0] * right * time, b - slopes[1] * left * time, b])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two keys, one second apart, with values 0 and 1.
    fn curve(kind: i64, numbers: [f64; 4]) -> Curve {
        Curve { times: vec![0.0, 1.0], values: vec![0.0, 1.0], ways: vec![(kind, numbers); 2] }
    }

    #[test]
    fn values_between_keys_follow_their_kind() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} instead of {b}");
        near(curve(CONSTANT, [0.0; 4]).at(0.9), 0.0);
        near(curve(CONSTANT | NEXT, [0.0; 4]).at(0.1), 1.0);
        near(curve(1 << 2, [0.0; 4]).at(0.3), 0.3);
        // Flat at both ends, and as steep as a straight line.
        near(curve(CUBIC | GIVEN, [0.0; 4]).at(0.25), 0.15625);
        near(curve(CUBIC | GIVEN, [1.0, 1.0, 0.0, 0.0]).at(0.25), 0.25);
        // Weights of a third written out are the usual ones.
        let packed = f64::from(f32::from_bits(3333 << 16 | 3333));
        let weighted = curve(CUBIC | GIVEN | WEIGHTED[0] | WEIGHTED[1], [0.0, 0.0, packed, 0.0]);
        assert!((weighted.at(0.25) - 0.15625).abs() < 1e-3);
        near(curve(CUBIC | AUTO, [0.0; 4]).at(0.25), 0.25);
        near(curve(CUBIC | AUTO | PROGRESSIVE, [0.0; 4]).at(0.25), 0.15625);
        // Given slopes lead away from two equal values.
        let level = |slope: f64| Curve { values: vec![1.0; 2], ..curve(CUBIC | GIVEN, [slope, 0.0, 0.0, 0.0]) };
        assert!(level(0.0).stays(1.0, 1e-3) && !level(0.0).stays(0.0, 1e-3));
        assert!(!level(1.0).stays(1.0, 1e-3) && level(1.0).at(0.5) > 1.1);
        // Outside of the keys the value stays.
        near(curve(CUBIC, [0.0; 4]).at(-5.0), 0.0);
        near(curve(CUBIC, [0.0; 4]).at(5.0), 1.0);
    }
}
