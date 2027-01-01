//! Outlines of a text with straight lines instead of curves.

use glam::Vec2;
use skrifa::{DrawMemory, Font, PathSink, ScalerFont};

/// From one line of text to the next, in heights of a capital letter.
const LINE: f32 = 1.7;

/// Collects the outlines of letters.
struct Pen {
    outlines: Vec<Vec<Vec2>>,
    /// Where the letter starts, in units of the font.
    start: f32,
    detail: u32,
}

impl Pen {
    fn add(&mut self, x: f32, y: f32) {
        let point = Vec2::new(x + self.start, y);
        self.outlines.last_mut().into_iter().for_each(|o| o.push(point));
    }

    fn last(&self) -> Vec2 {
        self.outlines.last().and_then(|o| o.last()).copied().unwrap_or_default() - Vec2::X * self.start
    }

    /// Follows a curve; `at` gives its places from 0 to 1.
    fn follow(&mut self, steps: u32, at: impl Fn(f32) -> Vec2) {
        for i in 1..=steps {
            let p = at(i as f32 / steps as f32);
            self.add(p.x, p.y);
        }
    }
}

impl PathSink for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.outlines.push(Vec::new());
        self.add(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.add(x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, b, c) = (self.last(), Vec2::new(cx, cy), Vec2::new(x, y));
        self.follow(self.detail, |t| a.lerp(b, t).lerp(b.lerp(c, t), t));
    }

    fn curve_to(&mut self, bx: f32, by: f32, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.last(), Vec2::new(bx, by), Vec2::new(cx, cy), Vec2::new(x, y));
        // One of these goes as far around as two of the others.
        self.follow(self.detail * 2, |t| {
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
        });
    }

    fn close(&mut self) {}
}

/// Outlines of all letters, where a capital letter is 1 high. Lines are centered.
pub fn outlines(text: &str, font: &Font, detail: u32) -> Result<Vec<Vec<Vec2>>, String> {
    let scaler = ScalerFont::unhinted(font.clone(), None);
    let (map, sizes, metrics) = (font.charmap(), font.glyph_metrics(), font.metrics());
    let capital =
        metrics.cap_height.map(|h| h.to_f32()).filter(|&h| h > 0.0).unwrap_or(f32::from(font.units_per_em()) * 0.7);
    let mut out = Vec::new();
    for (row, line) in text.lines().enumerate() {
        let mut pen = Pen { outlines: Vec::new(), start: 0.0, detail };
        for letter in line.chars() {
            let letter = if letter.is_whitespace() { ' ' } else { letter };
            let glyph = map.map_unicode(letter).ok_or_else(|| format!("this font has no letter: {letter}"))?;
            if let Some(outline) = scaler.outline(glyph) {
                outline
                    .draw(DrawMemory::Scratch, &mut pen)
                    .map_err(|e| format!("this font has a damaged letter: {letter} ({e})"))?;
            }
            pen.start += sizes.h_advance(glyph);
        }
        let origin = Vec2::new(pen.start * 0.5, row as f32 * LINE * capital);
        // Four digits are finer than a hair and keep files small.
        let place = |p: &Vec2| ((*p - origin) / capital * 1e4).round() / 1e4;
        out.extend(pen.outlines.iter().map(|o| o.iter().map(place).collect()));
    }
    Ok(out)
}
