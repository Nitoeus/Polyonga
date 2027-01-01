//! The binary form of FBX 7.4: a tree of named records, each with values and records below it.

const MAGIC: &[u8] = b"Kaydara FBX Binary\x20\x20\x00\x1a\x00";
pub(super) const VERSION: u32 = 7400;
/// Programs check that the time in the file fits to these numbers, in a way that nobody
/// wrote down. So every file has the same time.
pub(super) const TIME: &str = "1970-01-01 10:00:00:000";
pub(super) const FILE_ID: [u8; 16] =
    [0x28, 0xb3, 0x2a, 0xeb, 0xb6, 0x24, 0xcc, 0xc2, 0xbf, 0xc8, 0xb0, 0x2a, 0xa9, 0x2b, 0xfc, 0xf1];
const FOOT_ID: [u8; 16] =
    [0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e];
const END: [u8; 16] = [0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b];
/// Stands after the last record below another one.
const NOTHING: [u8; 13] = [0; 13];

pub(super) enum Value {
    Int(i32),
    Long(i64),
    Double(f64),
    Text(String),
    Bytes(Vec<u8>),
    Ints(Vec<i32>),
    Longs(Vec<i64>),
    Floats(Vec<f32>),
    Doubles(Vec<f64>),
}

macro_rules! from {
    ($($kind:ident: $type:ty),*) => {
        $(impl From<$type> for Value {
            fn from(value: $type) -> Self {
                Self::$kind(value.into())
            }
        })*
    };
}
from!(Int: i32, Long: i64, Double: f64, Text: &str, Text: String, Bytes: Vec<u8>, Ints: Vec<i32>, Longs: Vec<i64>,
    Floats: Vec<f32>, Doubles: Vec<f64>);

pub(super) struct Node {
    pub name: &'static str,
    values: Vec<Value>,
    children: Vec<Node>,
}

impl Node {
    pub fn new(name: &'static str) -> Self {
        Self { name, values: Vec::new(), children: Vec::new() }
    }

    pub fn of(name: &'static str, value: impl Into<Value>) -> Self {
        Self::new(name).value(value)
    }

    /// Something that others can refer to.
    pub fn object(kind: &'static str, id: i64, name: &str, class: &str, detail: &str) -> Self {
        Self::of(kind, id).value(format!("{name}\0\x01{class}")).value(detail)
    }

    pub fn value(mut self, value: impl Into<Value>) -> Self {
        self.values.push(value.into());
        self
    }

    pub fn with(mut self, children: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(children);
        self
    }

    /// A list of settings.
    pub fn settings(self, settings: impl IntoIterator<Item = Node>) -> Self {
        self.with([Node::new("Properties70").with(settings)])
    }

    fn write(&self, out: &mut Vec<u8>) -> Result<(), String> {
        let start = out.len();
        out.extend([0; 12]);
        out.push(self.name.len() as u8);
        out.extend(self.name.as_bytes());
        let values = out.len();
        self.values.iter().try_for_each(|v| v.write(out))?;
        let size = out.len() - values;
        self.children.iter().try_for_each(|c| c.write(out))?;
        if !self.children.is_empty() || self.values.is_empty() || self.name.starts_with("Animation") {
            out.extend(NOTHING);
        }
        for (i, number) in [out.len(), self.values.len(), size].into_iter().enumerate() {
            out[start + i * 4..][..4].copy_from_slice(&length(number)?);
        }
        Ok(())
    }
}

fn length(number: usize) -> Result<[u8; 4], String> {
    let number = u32::try_from(number).map_err(|_| "the model is too large for an FBX file")?;
    Ok(number.to_le_bytes())
}

impl Value {
    fn write(&self, out: &mut Vec<u8>) -> Result<(), String> {
        fn list<const N: usize>(
            out: &mut Vec<u8>,
            code: u8,
            count: usize,
            bytes: impl Iterator<Item = [u8; N]>,
        ) -> Result<(), String> {
            const PLAIN: [u8; 4] = [0; 4];
            out.push(code);
            for number in [length(count)?, PLAIN, length(count * N)?] {
                out.extend(number);
            }
            out.extend(bytes.flatten());
            Ok(())
        }
        let mut single = |code: u8, bytes: &[u8]| {
            out.push(code);
            out.extend(bytes);
        };
        match self {
            Self::Int(v) => single(b'I', &v.to_le_bytes()),
            Self::Long(v) => single(b'L', &v.to_le_bytes()),
            Self::Double(v) => single(b'D', &v.to_le_bytes()),
            Self::Text(text) => {
                single(b'S', &length(text.len())?);
                out.extend(text.as_bytes());
            }
            Self::Bytes(bytes) => {
                single(b'R', &length(bytes.len())?);
                out.extend(bytes);
            }
            Self::Ints(all) => list(out, b'i', all.len(), all.iter().map(|v| v.to_le_bytes()))?,
            Self::Longs(all) => list(out, b'l', all.len(), all.iter().map(|v| v.to_le_bytes()))?,
            Self::Floats(all) => list(out, b'f', all.len(), all.iter().map(|v| v.to_le_bytes()))?,
            Self::Doubles(all) => list(out, b'd', all.len(), all.iter().map(|v| v.to_le_bytes()))?,
        }
        Ok(())
    }
}

/// The finished file.
pub(super) fn file(records: &[Node]) -> Result<Vec<u8>, String> {
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    records.iter().try_for_each(|r| r.write(&mut out))?;
    out.extend(NOTHING);
    out.extend(FOOT_ID);
    out.extend([0; 4]);
    out.resize((out.len() + 1).next_multiple_of(16), 0);
    out.extend(VERSION.to_le_bytes());
    out.extend([0; 120]);
    out.extend(END);
    Ok(out)
}
