//! Undo steps without a fixed limit. Objects are shared between steps, so most steps cost
//! almost nothing. When big meshes add up, the oldest steps move to a temporary file.

mod pictures;

use crate::document::Document;
use crate::morph::Morphs;
use crate::object::{Object, ObjectId};
use crate::palette::Palette;
use crate::reference::Reference;
use crate::{container, log, scratch::ScratchFile};
use glam::Vec3;
use pictures::{Head, Past};
use polyonga_geometry::{Shape, SharedMesh};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Memory that steps can use before older ones move to the disk.
const BUDGET: usize = 256 * 1024 * 1024;

#[derive(Clone)]
pub struct Snapshot {
    pub doc: Document,
    pub revision: u64,
}

enum Place {
    /// Without its pictures, except for the newest step.
    Memory(Document),
    /// Differences to the next step, at this position of the file.
    Disk { start: u64, length: u64 },
}

struct Step {
    revision: u64,
    place: Place,
    /// Pictures as differences to the next step, while the step is in memory.
    pictures: Vec<Past>,
    /// Bytes that only this step needs.
    cost: usize,
}

/// Steps in one direction. The newest one is always in memory.
pub struct History {
    steps: Vec<Step>,
    in_memory: usize,
    budget: usize,
    /// Steps before this one are on the disk.
    on_disk: usize,
    file: Option<ScratchFile>,
    is_disk_broken: bool,
}

impl Default for History {
    fn default() -> Self {
        Self::with_budget(BUDGET)
    }
}

impl History {
    pub fn with_budget(budget: usize) -> Self {
        Self { steps: Vec::new(), in_memory: 0, budget, on_disk: 0, file: None, is_disk_broken: false }
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Number of steps that are on the disk.
    pub fn on_disk(&self) -> usize {
        self.on_disk
    }

    pub fn contains(&self, revision: u64) -> bool {
        self.steps.iter().any(|s| s.revision == revision)
    }

    pub fn clear(&mut self) {
        *self = Self::with_budget(self.budget);
    }

    pub fn push(&mut self, snapshot: Snapshot) {
        if let Some(Step { place: Place::Memory(doc), pictures, cost, .. }) = self.steps.last_mut() {
            *pictures = std::mem::take(&mut doc.images).iter().map(|p| Past::new(p, &snapshot.doc.images)).collect();
            let pixels: usize = pictures.iter().map(|p| p.bytes().len()).sum();
            *cost = own_size(doc, &snapshot.doc) + pixels;
            self.in_memory += *cost;
        }
        let place = Place::Memory(snapshot.doc);
        self.steps.push(Step { revision: snapshot.revision, place, pictures: Vec::new(), cost: 0 });
        while self.in_memory > self.budget && self.on_disk + 1 < self.steps.len() && !self.is_disk_broken {
            if let Err(e) = self.move_oldest() {
                log::write(format!("undo steps stay in memory: {e}"));
                self.is_disk_broken = true;
            }
        }
    }

    pub fn pop(&mut self) -> Option<Snapshot> {
        // Loaded first, so a step that cannot be read stays where it is.
        let newest = match &self.steps.last()?.place {
            Place::Memory(doc) => doc.clone(),
            Place::Disk { .. } => return None,
        };
        if let Some(below) = self.steps.len().checked_sub(2) {
            match self.complete(below, &newest) {
                Ok(doc) => {
                    let step = &mut self.steps[below];
                    (step.place, step.pictures) = (Place::Memory(doc), Vec::new());
                    self.on_disk = self.on_disk.min(below);
                }
                Err(e) => {
                    log::write(format!("older undo steps are lost: {e}"));
                    self.steps.drain(..=below);
                    (self.on_disk, self.in_memory) = (0, 0);
                }
            }
        }
        let step = self.steps.pop()?;
        Some(Snapshot { doc: newest, revision: step.revision })
    }

    /// A step with everything that it shares with the next one.
    fn complete(&mut self, i: usize, next: &Document) -> Result<Document, String> {
        let step = &self.steps[i];
        match &step.place {
            Place::Memory(doc) => {
                let images = step.pictures.iter().map(|p| p.restore(&next.images)).collect::<Result<_, _>>()?;
                self.in_memory -= step.cost;
                Ok(Document { images, ..doc.clone() })
            }
            &Place::Disk { start, length } => self.read(start, length, next),
        }
    }

    fn move_oldest(&mut self) -> Result<(), String> {
        let i = self.on_disk;
        let (Place::Memory(old), Place::Memory(next)) = (&self.steps[i].place, &self.steps[i + 1].place) else {
            return Err("the next step is missing".into());
        };
        let pictures = &self.steps[i].pictures;
        let text = serde_json::to_vec(&Difference::new(old, next, pictures)).map_err(|e| e.to_string())?;
        let bytes = container::join(&text, pictures.iter().map(Past::bytes));
        let file = match &mut self.file {
            Some(file) => file,
            None => self.file.insert(ScratchFile::create()?),
        };
        let start = file.append(&bytes)?;
        self.steps[i].place = Place::Disk { start, length: bytes.len() as u64 };
        self.steps[i].pictures.clear();
        self.in_memory -= self.steps[i].cost;
        self.on_disk += 1;
        Ok(())
    }

    /// Reads the last step of the file and frees its space.
    fn read(&mut self, start: u64, length: u64, next: &Document) -> Result<Document, String> {
        let file = self.file.as_mut().ok_or("the file is missing")?;
        let bytes = file.take(start, length)?;
        let (text, blocks) = container::split(&bytes)?;
        let difference: Difference = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        difference.apply(next, &blocks)
    }
}

/// What a project needs to become an earlier one.
#[derive(Serialize, Deserialize)]
struct Difference {
    name: String,
    palette: Palette,
    next_id: u32,
    order: Vec<ObjectId>,
    changed: Vec<Arc<Object>>,
    /// Meshes where only points moved, as every brush stroke does.
    moved: Vec<Moved>,
    images: Vec<Head>,
    references: Vec<Reference>,
}

/// Earlier places of some points of a mesh.
#[derive(Serialize, Deserialize)]
struct Moved {
    id: ObjectId,
    points: Vec<(u32, Vec3)>,
}

impl Moved {
    /// `None` when more than the places is different.
    fn new(old: &Object, next: &Document) -> Option<Self> {
        let next = next.get(old.id)?;
        let (Some(Shape::Mesh(a)), Some(Shape::Mesh(b))) = (&old.shape, &next.shape) else { return None };
        if a.positions.len() != b.positions.len()
            || a.faces != b.faces
            || a.sharp != b.sharp
            || !old.same_settings(next)
        {
            return None;
        }
        let pairs = a.positions.iter().zip(&b.positions).enumerate();
        let points = pairs.filter(|(_, (a, b))| a != b).map(|(i, (a, _))| (i as u32, *a)).collect();
        Some(Self { id: old.id, points })
    }

    fn apply(&self, next: &Document) -> Result<Arc<Object>, String> {
        let mut object = next.require(self.id)?.clone();
        let Some(Shape::Mesh(mesh)) = &mut Arc::make_mut(&mut object).shape else {
            return Err(format!("object {} is not a mesh", self.id.0));
        };
        for &(i, p) in &self.points {
            *mesh.positions.get_mut(i as usize).ok_or("a point is missing")? = p;
        }
        Ok(object)
    }
}

impl Difference {
    fn new(old: &Document, next: &Document, pictures: &[Past]) -> Self {
        let mut moved = Vec::new();
        let mut whole = Vec::new();
        for object in changed(old, next) {
            match Moved::new(object, next) {
                Some(points) => moved.push(points),
                None => whole.push(object.clone()),
            }
        }
        Self {
            name: old.name.clone(),
            palette: old.palette.clone(),
            next_id: old.next_id,
            order: old.objects.iter().map(|o| o.id).collect(),
            changed: whole,
            moved,
            images: pictures.iter().map(Past::head).collect(),
            references: old.references.clone(),
        }
    }

    fn apply(self, next: &Document, blocks: &[&[u8]]) -> Result<Document, String> {
        let images = self.images.iter().zip(blocks).map(|(head, bytes)| head.restore(bytes, &next.images));
        let images = images.collect::<Result<_, _>>()?;
        let find = |id: ObjectId| {
            if let Some(moved) = self.moved.iter().find(|m| m.id == id) {
                return moved.apply(next);
            }
            let changed = self.changed.iter().find(|o| o.id == id);
            changed.or_else(|| next.get(id)).cloned().ok_or_else(|| format!("object {} is missing", id.0))
        };
        let objects = self.order.iter().map(|&id| find(id)).collect::<Result<_, _>>()?;
        let (palette, references) = (self.palette, self.references);
        Ok(Document { name: self.name, palette, objects, next_id: self.next_id, images, references })
    }
}

/// Objects of `old` that `next` does not share.
fn changed<'a>(old: &'a Document, next: &'a Document) -> impl Iterator<Item = &'a Arc<Object>> {
    old.objects
        .iter()
        .enumerate()
        .filter(|(i, object)| {
            // Most objects keep their place in the list.
            let same_place = next.objects.get(*i).filter(|o| o.id == object.id);
            !same_place.or_else(|| next.get(object.id)).is_some_and(|o| Arc::ptr_eq(o, object))
        })
        .map(|(_, object)| object)
}

fn own_size(old: &Document, next: &Document) -> usize {
    let weights = |object: &Arc<Object>| object.weights.as_ref().map_or(0, |w| w.size());
    let morphs = |object: &Arc<Object>| {
        let is_kept = |m: &&Arc<Morphs>| {
            next.get(object.id).and_then(|o| o.morphs.as_ref()).is_some_and(|other| Arc::ptr_eq(m, other))
        };
        object.morphs.as_ref().filter(|m| !is_kept(m)).map_or(0, |m| m.size())
    };
    let is_kept = |id: ObjectId, mesh: &SharedMesh| {
        next.get(id).is_some_and(|o| matches!(&o.shape, Some(Shape::Mesh(other)) if other.is_same(mesh)))
    };
    let size = |object: &Arc<Object>| match &object.shape {
        Some(Shape::Mesh(mesh)) if !is_kept(object.id, mesh) => {
            let corners: usize = mesh.faces.iter().map(|f| f.verts.len()).sum();
            mesh.positions.len() * 12 + mesh.faces.len() * 48 + corners * 4
        }
        _ => 512,
    };
    let clips = |object: &Arc<Object>| object.rig.as_ref().map_or(0, |rig| rig.clips().iter().map(|c| c.size()).sum());
    changed(old, next).map(|o| size(o) + weights(o) + morphs(o) + clips(o)).sum::<usize>() + old.objects.len() * 8
}
