//! Pictures of earlier steps. Only what the next step has not is kept, because a brush
//! stroke changes a small part of a large picture.

use crate::image::Image;
use crate::texture::{ImageId, Picture};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Pixels along each side of the squares that are compared.
const TILE: usize = 64;

enum Pixels {
    /// The next step has the same picture.
    Same,
    /// Squares that are different, one after the other.
    Tiles(Vec<u32>, Vec<u8>),
    All(Arc<Picture>),
}

/// Picture of an earlier step.
pub struct Past {
    id: ImageId,
    name: String,
    size: [usize; 2],
    pixels: Pixels,
}

/// What the text of a step tells about a picture. The pixels follow behind the text.
#[derive(Serialize, Deserialize)]
pub struct Head {
    id: ImageId,
    name: String,
    size: [usize; 2],
    /// Numbers of the squares, or none for all pixels.
    tiles: Option<Vec<u32>>,
}

impl Past {
    pub fn new(old: &Arc<Picture>, next: &[Arc<Picture>]) -> Self {
        let size = old.image.size();
        let next = next.iter().find(|n| n.id == old.id && n.image.size() == size);
        let pixels = match next {
            Some(next) if Arc::ptr_eq(next, old) => Pixels::Same,
            Some(next) => {
                let (tiles, bytes) = difference(&old.image, &next.image);
                // Many squares are no better than the picture, which others may still use.
                if bytes.len() * 2 < old.image.rgba.len() {
                    Pixels::Tiles(tiles, bytes)
                } else {
                    Pixels::All(old.clone())
                }
            }
            None => Pixels::All(old.clone()),
        };
        Self { id: old.id, name: old.name.clone(), size, pixels }
    }

    /// Bytes behind the text.
    pub fn bytes(&self) -> &[u8] {
        match &self.pixels {
            Pixels::Same => &[],
            Pixels::Tiles(_, bytes) => bytes,
            Pixels::All(picture) => &picture.image.rgba,
        }
    }

    pub fn head(&self) -> Head {
        let tiles = match &self.pixels {
            Pixels::Same => Some(Vec::new()),
            Pixels::Tiles(tiles, _) => Some(tiles.clone()),
            Pixels::All(_) => None,
        };
        Head { id: self.id, name: self.name.clone(), size: self.size, tiles }
    }

    pub fn restore(&self, next: &[Arc<Picture>]) -> Result<Arc<Picture>, String> {
        let (tiles, bytes) = match &self.pixels {
            Pixels::All(picture) => return Ok(picture.clone()),
            Pixels::Same => (&[][..], &[][..]),
            Pixels::Tiles(tiles, bytes) => (&tiles[..], &bytes[..]),
        };
        restore(self.id, &self.name, self.size, tiles, bytes, next)
    }
}

impl Head {
    pub fn restore(&self, bytes: &[u8], next: &[Arc<Picture>]) -> Result<Arc<Picture>, String> {
        if let Some(tiles) = &self.tiles {
            return restore(self.id, &self.name, self.size, tiles, bytes, next);
        }
        let [width, height] = self.size.map(|s| s as u32);
        Ok(Arc::new(Picture::new(self.id, &self.name, Image { width, height, rgba: bytes.to_vec() })))
    }
}

fn restore(
    id: ImageId,
    name: &str,
    size: [usize; 2],
    tiles: &[u32],
    mut bytes: &[u8],
    next: &[Arc<Picture>],
) -> Result<Arc<Picture>, String> {
    let next = next.iter().find(|n| n.id == id && n.image.size() == size).ok_or("a picture is missing")?;
    if tiles.is_empty() {
        return Ok(next.clone());
    }
    let mut image = next.image.clone();
    for &tile in tiles {
        for row in rows(tile as usize, size) {
            let (own, rest) = bytes.split_at_checked(row.len()).ok_or("a picture is not complete")?;
            image.rgba.get_mut(row).ok_or("a picture is not complete")?.copy_from_slice(own);
            bytes = rest;
        }
    }
    Ok(Arc::new(Picture::new(id, name, image)))
}

/// Squares of `old` that `next` does not have.
fn difference(old: &Image, next: &Image) -> (Vec<u32>, Vec<u8>) {
    let size = old.size();
    let (mut tiles, mut bytes) = (Vec::new(), Vec::new());
    for tile in 0..size[0].div_ceil(TILE) * size[1].div_ceil(TILE) {
        if rows(tile, size).any(|row| old.rgba[row.clone()] != next.rgba[row]) {
            tiles.push(tile as u32);
            rows(tile, size).for_each(|row| bytes.extend_from_slice(&old.rgba[row]));
        }
    }
    (tiles, bytes)
}

/// Bytes of each row of a square.
fn rows(tile: usize, [width, height]: [usize; 2]) -> impl Iterator<Item = std::ops::Range<usize>> {
    let columns = width.div_ceil(TILE).max(1);
    let (left, top) = (tile % columns * TILE, tile / columns * TILE);
    let right = (left + TILE).min(width);
    (top..(top + TILE).min(height)).map(move |y| (y * width + left) * 4..(y * width + right) * 4)
}
