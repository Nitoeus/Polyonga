//! Names from files. They can have any length, and some are copied for every use of a shape.

/// Letters of a name that stay.
const MOST: usize = 120;

/// A name that people can still read.
pub fn short(name: &str) -> &str {
    cut(name, MOST)
}

/// The same with another length.
pub fn cut(name: &str, most: usize) -> &str {
    let name = name.trim();
    let end = name.char_indices().nth(most).map_or(name.len(), |(end, _)| end);
    name[..end].trim_end()
}

/// A name, and then the same with numbers.
pub fn numbered(name: &str, from: usize) -> impl Iterator<Item = String> {
    (from..).map(move |n| if n == 1 { name.to_owned() } else { format!("{name} {n}") })
}
