//! Text followed by blocks of bytes, for data that would be large as JSON.
//!
//! `PLYG`, layout version (4 bytes), number of parts (4 bytes), then for every part its
//! length (8 bytes) and its bytes. The first part is the text. Numbers are little-endian.

const MAGIC: &[u8; 4] = b"PLYG";
const LAYOUT: u32 = 1;

pub fn is_container(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

pub fn join<'a>(text: &'a [u8], blocks: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let parts: Vec<&[u8]> = std::iter::once(text).chain(blocks).collect();
    let mut out = Vec::with_capacity(12 + parts.iter().map(|p| p.len() + 8).sum::<usize>());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&LAYOUT.to_le_bytes());
    out.extend_from_slice(&(parts.len() as u32).to_le_bytes());
    for part in parts {
        out.extend_from_slice(&(part.len() as u64).to_le_bytes());
        out.extend_from_slice(part);
    }
    out
}

/// The text and its blocks.
pub fn split(bytes: &[u8]) -> Result<(&[u8], Vec<&[u8]>), String> {
    let mut rest = bytes.strip_prefix(MAGIC).ok_or("not a Polyonga project")?;
    if number(&mut rest)? != LAYOUT {
        return Err("this project was made with a newer version of Polyonga".into());
    }
    let count = number(&mut rest)?;
    let mut parts = Vec::new();
    for _ in 0..count {
        let length = u64::from_le_bytes(*take(&mut rest)?);
        // A length beyond the end of the file must not reserve any memory.
        let length = usize::try_from(length).ok().filter(|l| *l <= rest.len()).ok_or(CUT_OFF)?;
        let (part, next) = rest.split_at(length);
        parts.push(part);
        rest = next;
    }
    if parts.is_empty() {
        return Err(CUT_OFF.into());
    }
    Ok((parts.remove(0), parts))
}

const CUT_OFF: &str = "the project is damaged: its end is missing";

fn take<'a, const N: usize>(rest: &mut &'a [u8]) -> Result<&'a [u8; N], String> {
    let (first, next) = rest.split_first_chunk::<N>().ok_or(CUT_OFF)?;
    *rest = next;
    Ok(first)
}

fn number(rest: &mut &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(*take(rest)?))
}
