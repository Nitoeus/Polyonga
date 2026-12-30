//! Finds commands, shapes, modifiers, parts and palettes by words of both languages.

use super::{COMMANDS, Command, Needs};
use crate::actions::Action;
use crate::editor::Editor;
use crate::i18n::I18n;
use crate::icons::Icon;
use crate::placing::shape_part;
use polyonga_core::geometry::{Modifier, Shape};
use polyonga_core::library::Part;
use polyonga_core::palette::PalettePreset;
use polyonga_core::{Lang, Palette, Session};

/// Offered before anything was typed.
const USUAL: [&str; 10] = [
    "action.duplicate",
    "action.group",
    "action.drop",
    "look.make_smooth",
    "action.edit_mesh",
    "workspace.color",
    "view.frame",
    "action.save",
    "export.glb",
    "action.help",
];

/// Commands that cannot run right now come after others that fit about as well.
const UNAVAILABLE: u32 = 3;

pub enum Entry<'a> {
    Command(&'static Command),
    Shape(Shape),
    Modifier(Modifier),
    Part(&'a Part),
    Palette(&'static PalettePreset),
}

impl Entry<'_> {
    pub fn icon(&self) -> Icon {
        match self {
            Self::Command(command) => command.icon,
            Self::Shape(_) | Self::Modifier(_) => Icon::Shape,
            Self::Part(_) => Icon::Parts,
            Self::Palette(_) => Icon::Palette,
        }
    }

    /// Key of the text that tells where it belongs.
    pub fn group(&self) -> &'static str {
        match self {
            Self::Command(command) => command.group,
            Self::Shape(_) => "tab.shapes",
            Self::Modifier(_) => "prop.modifiers",
            Self::Part(_) => "tab.parts",
            Self::Palette(_) => "palette.preset",
        }
    }

    pub fn missing(&self, ed: &Editor, session: &Session) -> Option<&'static str> {
        match self {
            Self::Command(command) => command.needs.missing(ed, session),
            Self::Modifier(_) => Needs::Shape.missing(ed, session),
            _ => None,
        }
    }

    pub fn action(&self, ed: &Editor, session: &Session) -> Action {
        match self {
            Self::Command(command) => (command.action)(ed, session),
            Self::Shape(shape) => {
                let color = &session.doc().palette.get(ed.active_swatch(session)).name;
                Action::Place(shape_part(shape.clone(), ed.i18n(), color))
            }
            Self::Modifier(modifier) => Action::AddModifier(modifier.clone()),
            Self::Part(part) => Action::Place(Part::clone(part)),
            Self::Palette(preset) => Action::Preset(&preset.id),
        }
    }

    pub fn name(&self, i18n: I18n) -> &str {
        match self {
            Self::Command(command) => command.name(i18n),
            Self::Shape(shape) => i18n.sub("shape", shape.kind()),
            Self::Modifier(modifier) => i18n.sub("modifier", modifier.kind()),
            Self::Part(part) => part.name.get(i18n.0),
            Self::Palette(preset) => preset.name.get(i18n.0),
        }
    }

    /// Key of its other names, such as `search.action.drop`.
    fn words(&self) -> Option<String> {
        match self {
            Self::Command(command) => Some(format!("search.{}", command.id)),
            Self::Shape(shape) => Some(format!("search.shape.{}", shape.kind())),
            Self::Modifier(modifier) => Some(format!("search.modifier.{}", modifier.kind())),
            Self::Part(_) | Self::Palette(_) => None,
        }
    }
}

/// The best matches first.
pub fn find<'a>(query: &str, ed: &'a Editor, session: &Session, limit: usize) -> Vec<Entry<'a>> {
    let query = plain(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return USUAL.iter().map(|id| Entry::Command(Command::get(id))).take(limit).collect();
    }
    let commands = COMMANDS.iter().map(Entry::Command);
    let shapes = Shape::all().into_iter().map(Entry::Shape);
    let modifiers = Modifier::all().into_iter().map(Entry::Modifier);
    let parts = ed.library.kits.iter().flat_map(|k| &k.parts).map(Entry::Part);
    let palettes = Palette::presets().iter().map(Entry::Palette);
    let all = shapes.chain(modifiers).chain(commands).chain(parts).chain(palettes);
    let mut found: Vec<(u32, Entry)> = all
        .filter_map(|entry| {
            let score = score(&words, &entry, ed.i18n())?;
            let penalty = if entry.missing(ed, session).is_some() { UNAVAILABLE } else { 0 };
            Some((score + penalty, entry))
        })
        .collect();
    found.sort_by_key(|(score, _)| *score);
    found.into_iter().map(|(_, entry)| entry).take(limit).collect()
}

/// Lower is better; `None` when a word does not occur at all.
fn score(words: &[&str], entry: &Entry, i18n: I18n) -> Option<u32> {
    let name = plain(entry.name(i18n));
    let other = if i18n.0 == Lang::Tr { Lang::En } else { Lang::Tr };
    let mut more = plain(entry.name(I18n(other)));
    for lang in [Lang::En, Lang::Tr] {
        if let Some(text) = entry.words().and_then(|key| I18n(lang).find(&key)) {
            more.push(' ');
            more.push_str(&plain(text));
        }
    }
    let starts = |text: &str, word: &str| text.split_whitespace().any(|w| w.starts_with(word));
    let start = if name.starts_with(&words.join(" ")) { 0 } else { 1 };
    words.iter().try_fold(start, |sum, word| {
        let points = if starts(&name, word) {
            0
        } else if starts(&more, word) {
            1
        } else if word.len() > 2 && name.contains(word) {
            4
        } else {
            return None;
        };
        Some(sum + points)
    })
}

/// Lower case without Turkish letters, so that "yuvarla", "ISIK" and "ışık" are all found.
fn plain(text: &str) -> String {
    let lower = text.chars().flat_map(char::to_lowercase);
    let simple = lower.filter_map(|c| match c {
        'ı' => Some('i'),
        'ş' => Some('s'),
        'ğ' => Some('g'),
        'ü' => Some('u'),
        'ö' => Some('o'),
        'ç' => Some('c'),
        // Signs that some keyboards add to a letter, such as the dot of a capital i.
        '\u{300}'..='\u{36f}' => None,
        '…' | '/' | '-' | '(' | ')' | ',' => Some(' '),
        c => Some(c),
    });
    simple.collect()
}
