//! The binary form of FBX: a tree of named records, each with values and records below it.
//! Nothing in it is trusted.

use super::{Result, damaged};
use flate2::read::ZlibDecoder;
use std::io::Read;

const MAGIC: &[u8] = b"Kaydara FBX Binary\x20\x20\x00";
/// Bytes that lists may have when they are unpacked, so that a small file cannot fill the memory.
const MOST_BYTES: usize = 1 << 29;
const MOST_LEVELS: usize = 64;
/// Records below another that are looked through for a name. Longer ones are lists.
const MOST_CHILDREN: usize = 500;

pub enum Value {
    Whole(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
    Wholes(Vec<i64>),
    Reals(Vec<f64>),
}

#[derive(Default)]
pub struct Record {
    pub name: String,
    pub values: Vec<Value>,
    pub children: Vec<Record>,
}

impl Record {
    pub fn child(&self, name: &str) -> Option<&Record> {
        self.children.iter().take(MOST_CHILDREN).find(|c| c.name == name)
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Record> {
        self.children.iter().filter(move |c| c.name == name)
    }

    pub fn text(&self, i: usize) -> Option<&str> {
        match self.values.get(i)? {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn whole(&self, i: usize) -> Option<i64> {
        match self.values.get(i)? {
            Value::Whole(n) => Some(*n),
            _ => None,
        }
    }

    pub fn real(&self, i: usize) -> Option<f64> {
        match self.values.get(i)? {
            Value::Whole(n) => Some(*n as f64),
            Value::Real(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }

    /// Text of a record below this one.
    pub fn text_of(&self, name: &str) -> &str {
        self.child(name).and_then(|c| c.text(0)).unwrap_or_default()
    }

    /// List of a record below this one; empty when there is none.
    pub fn wholes(&self, name: &str) -> &[i64] {
        match self.child(name).and_then(|c| c.values.first()) {
            Some(Value::Wholes(all)) => all,
            _ => &[],
        }
    }

    pub fn reals(&self, name: &str) -> &[f64] {
        match self.child(name).and_then(|c| c.values.first()) {
            Some(Value::Reals(all)) => all,
            _ => &[],
        }
    }
}

/// Reads all records of a file, below one without a name.
pub fn read(bytes: &[u8]) -> Result<Record> {
    if !bytes.starts_with(MAGIC) {
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
        let is_text = start.contains("FBXHeaderExtension") || start.trim_start().starts_with("; FBX");
        return Err(if is_text {
            "this FBX file is written as text; save it again as a binary FBX file".into()
        } else {
            "this is not an FBX file".into()
        });
    }
    let mut reader = Reader { bytes, at: MAGIC.len() + 2, is_wide: false, left: MOST_BYTES };
    let version = u32::from_le_bytes(reader.take()?);
    if version < 7000 {
        return Err("this FBX file is too old; save it again as FBX 2013 or newer".into());
    }
    reader.is_wide = version >= 7500;
    let mut root = Record::default();
    while let Some(record) = reader.record(0, bytes.len())? {
        root.children.push(record);
    }
    Ok(root)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Newer files have longer numbers.
    is_wide: bool,
    left: usize,
}

impl<'a> Reader<'a> {
    fn slice(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(length);
        let slice = end.and_then(|end| self.bytes.get(self.at..end)).ok_or_else(|| damaged("its end is missing"))?;
        self.at += length;
        Ok(slice)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.slice(N)?.try_into().map_err(|_| damaged("its end is missing"))
    }

    fn length(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take()?) as usize)
    }

    fn offset(&mut self) -> Result<usize> {
        if self.is_wide {
            usize::try_from(u64::from_le_bytes(self.take()?)).map_err(|_| damaged("a part is too long"))
        } else {
            self.length()
        }
    }

    fn text(&mut self, length: usize) -> Result<String> {
        Ok(String::from_utf8_lossy(self.slice(length)?).into_owned())
    }

    /// `None` after the last one. A record ends inside of the one above it, so that nothing is
    /// read twice.
    fn record(&mut self, level: usize, most: usize) -> Result<Option<Record>> {
        let (end, count, _) = (self.offset()?, self.offset()?, self.offset()?);
        let [name] = self.take()?;
        if end == 0 {
            return Ok(None);
        }
        if level > MOST_LEVELS || end < self.at || end > most {
            return Err(damaged("a part is too long"));
        }
        let mut record = Record { name: self.text(name.into())?, ..Record::default() };
        for _ in 0..count {
            record.values.push(self.value()?);
        }
        if self.at > end {
            return Err(damaged("a part is too long"));
        }
        while self.at < end {
            match self.record(level + 1, end)? {
                Some(child) => record.children.push(child),
                None => break,
            }
        }
        self.at = end;
        Ok(Some(record))
    }

    fn value(&mut self) -> Result<Value> {
        let [kind] = self.take()?;
        Ok(match kind {
            b'C' | b'B' | b'Z' => Value::Whole(u8::from_le_bytes(self.take()?).into()),
            b'Y' => Value::Whole(i16::from_le_bytes(self.take()?).into()),
            b'I' => Value::Whole(i32::from_le_bytes(self.take()?).into()),
            b'L' => Value::Whole(i64::from_le_bytes(self.take()?)),
            b'F' => Value::Real(f32::from_le_bytes(self.take()?).into()),
            b'D' => Value::Real(f64::from_le_bytes(self.take()?)),
            b'S' => {
                let length = self.length()?;
                Value::Text(self.text(length)?)
            }
            b'R' => {
                let length = self.length()?;
                Value::Bytes(self.slice(length)?.to_vec())
            }
            b'f' => Value::Reals(self.list(|n| f32::from_le_bytes(n).into())?),
            b'd' => Value::Reals(self.list(f64::from_le_bytes)?),
            b'i' => Value::Wholes(self.list(|n| i32::from_le_bytes(n).into())?),
            b'l' => Value::Wholes(self.list(i64::from_le_bytes)?),
            b'b' | b'c' => Value::Wholes(self.list(|[n]: [u8; 1]| n.into())?),
            _ => return Err(damaged("a value has an unknown kind")),
        })
    }

    fn list<const N: usize, T>(&mut self, one: impl Fn([u8; N]) -> T) -> Result<Vec<T>> {
        let (count, coding, packed) = (self.length()?, self.length()?, self.length()?);
        // Numbers can take more room here than in the file.
        let needed = count.checked_mul(N.max(size_of::<T>())).filter(|&needed| needed <= self.left);
        self.left -= needed.ok_or("the model is too large")?;
        let size = count * N;
        let all = |bytes: &[u8]| bytes.as_chunks::<N>().0.iter().map(|&n| one(n)).collect::<Vec<T>>();
        let out = match coding {
            0 => all(self.slice(size)?),
            1 => {
                let mut plain = Vec::new();
                let source = ZlibDecoder::new(self.slice(packed)?);
                source.take(size as u64).read_to_end(&mut plain).map_err(|e| damaged(&e.to_string()))?;
                all(&plain)
            }
            _ => return Err(damaged("a list has an unknown kind")),
        };
        if out.len() == count { Ok(out) } else { Err(damaged("numbers are missing")) }
    }
}
