//! Texts as solid letters. The outlines come from a font when a text changes, and stay in
//! the project so that it looks the same where that font is missing.

mod fonts;
mod outline;

pub use fonts::installed;

use crate::document::Document;
use crate::object::{Object, ObjectId};
use polyonga_geometry::shape::Text;
use polyonga_geometry::{Letters, Shape};
use std::sync::Arc;

/// Longer texts would make too many faces.
const MOST_LETTERS: usize = 200;
pub const MOST_DETAIL: u32 = 8;

/// Whether the letters are those of the text.
fn is_current(text: &Text) -> bool {
    let made = text.letters.made_for.as_ref();
    made.is_some_and(|(t, f, d)| (t.as_str(), f.as_str(), *d) == (&text.text, &text.font, text.detail))
}

fn make(text: &mut Text) -> Result<(), String> {
    if text.text.chars().count() > MOST_LETTERS {
        return Err("a text can have up to 200 letters".into());
    }
    if !(1..=MOST_DETAIL).contains(&text.detail) {
        return Err("detail of the text has to be between 1 and 8".into());
    }
    let outlines = outline::outlines(&text.text, &fonts::find(&text.font)?, text.detail)?;
    let letters = Letters { made_for: Some((text.text.clone(), text.font.clone(), text.detail)), outlines };
    letters.check()?;
    text.letters = letters;
    Ok(())
}

impl Document {
    /// Makes the letters of new and changed texts. Those of a file that do not fit to their
    /// text stay until it is changed.
    pub(crate) fn sync_texts(&mut self, before: &Document) -> Result<(), String> {
        let was_so = |id: ObjectId, text: &Text| match before.get(id).map(|o| &o.shape) {
            Some(Some(Shape::Text(old))) => {
                (&old.text, &old.font, old.detail) == (&text.text, &text.font, text.detail)
                    && old.letters == text.letters
            }
            _ => false,
        };
        let is_old =
            |o: &Arc<Object>| matches!(&o.shape, Some(Shape::Text(text)) if !is_current(text) && !was_so(o.id, text));
        for object in self.objects.iter_mut().filter(|o| is_old(o)) {
            if let Some(Shape::Text(text)) = &mut Arc::make_mut(object).shape {
                make(text)?;
            }
        }
        Ok(())
    }
}
