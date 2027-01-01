//! Meshes in the memory of the graphics card.

use crate::moving::Moving;
use crate::pipelines::Vertex;
use egui_wgpu::wgpu;
use polyonga_core::Evaluated;
use polyonga_core::geometry::triangulate::each_triangle;
use polyonga_core::geometry::{Face, Mesh, Normals, Uvs, parallel};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

/// Renders until an unused mesh is dropped.
const LIFETIME: u64 = 240;

/// Bytes of unused meshes that may stay. Every step of a drag makes another mesh, and hundreds
/// of large ones would fill the graphics card.
const SPARE: u64 = 64 << 20;

/// Changed faces that are closer than this in the list are written together.
const GAP: u32 = 64;

/// Faces that one thread turns into vertices at a time.
const SHARE: usize = 8192;

/// Faces that are turned into vertices before they are sent, which limits the memory.
const BATCH: usize = 250_000;

struct GpuMesh {
    buffer: wgpu::Buffer,
    count: u32,
    last_used: u64,
    /// Every color of the mesh once.
    swatches: Vec<u16>,
    /// First vertex of every face, for meshes that were patched.
    starts: Vec<u32>,
    /// Keeps the address used as cache key from being reused.
    source: Arc<Evaluated>,
    /// Only for surfaces that were shown in several poses.
    moving: Option<Moving>,
}

/// Keyed by the address of the evaluated mesh.
#[derive(Default)]
pub struct Meshes {
    known: HashMap<usize, GpuMesh>,
    clock: u64,
    changes: u64,
}

impl Meshes {
    /// Starts another frame, which forgets what was not drawn for a long time.
    pub fn begin(&mut self) {
        self.clock += 1;
        self.known.retain(|_, m| self.clock - m.last_used < LIFETIME);
        let unused = self.known.iter().filter(|(_, m)| m.last_used + 1 < self.clock);
        let mut unused: Vec<_> = unused.map(|(&key, m)| (m.last_used, key, m.buffer.size())).collect();
        unused.sort_unstable_by_key(|u| std::cmp::Reverse(u.0));
        let mut kept = 0;
        for (_, key, size) in unused {
            kept += size;
            if kept > SPARE {
                self.known.remove(&key);
            }
        }
    }

    /// Buffer with its number of vertices.
    pub fn get(&self, mesh: &Arc<Evaluated>) -> Option<(&wgpu::Buffer, u32)> {
        self.known.get(&key(mesh)).map(|m| (&m.buffer, m.count))
    }

    /// Whether any color of the mesh is like this.
    pub fn has(&self, mesh: &Arc<Evaluated>, is_wanted: impl Fn(u16) -> bool) -> bool {
        self.known.get(&key(mesh)).is_some_and(|m| m.swatches.iter().any(|&s| is_wanted(s)))
    }

    /// Buffer of a mesh that was shown before in another pose and is not needed now. Without
    /// this, every step of an animation would keep its own for a while.
    fn take_older(&mut self, source: &Arc<Evaluated>) -> Option<GpuMesh> {
        let rest = source.rest.as_ref()?;
        let is_older = |m: &GpuMesh| {
            let is_same = m.source.rest.as_ref().is_some_and(|r| Arc::ptr_eq(r, rest));
            is_same && m.last_used < self.clock
        };
        let key = *self.known.iter().find(|(_, m)| is_older(m))?.0;
        self.known.remove(&key)
    }

    /// Changes whenever a mesh looks different under the same address.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Makes sure that the graphics card has all of these.
    pub fn upload<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        sources: impl Iterator<Item = &'a Arc<Evaluated>>,
    ) {
        let (mut missing, mut found, mut faces) = (Vec::new(), HashSet::new(), 0);
        for source in sources {
            if self.is_ready(queue, source) || !found.insert(key(source)) {
                continue;
            }
            faces += source.mesh.faces.len();
            missing.push(source.clone());
            if faces >= BATCH {
                self.send(device, &std::mem::take(&mut missing));
                faces = 0;
            }
        }
        self.send(device, &missing);
    }

    fn is_ready(&mut self, queue: &wgpu::Queue, source: &Arc<Evaluated>) -> bool {
        if let Some(mesh) = self.known.get_mut(&key(source)) {
            mesh.last_used = self.clock;
            return true;
        }
        if let Some(mut mesh) = self.take_older(source) {
            let vertices = mesh.moving.get_or_insert_with(|| Moving::new(source)).in_pose(source);
            queue.write_buffer(&mesh.buffer, 0, bytemuck::cast_slice(vertices));
            (mesh.source, mesh.last_used) = (source.clone(), self.clock);
            self.known.insert(key(source), mesh);
            return true;
        }
        false
    }

    fn send(&mut self, device: &wgpu::Device, sources: &[Arc<Evaluated>]) {
        let shares = |source| parallel::ranges(source_faces(source), SHARE).map(move |faces| (source, faces));
        let jobs: Vec<(&Arc<Evaluated>, Range<usize>)> = sources.iter().flat_map(shares).collect();
        let mut parts = parallel::each(&jobs, |(source, faces)| vertices(source, faces.clone())).into_iter();
        for source in sources {
            let own: Vec<_> = parts.by_ref().take(source_faces(source).div_ceil(SHARE)).collect();
            self.keep(device, source, &own);
        }
    }

    /// Creates the buffer of a mesh from the vertices of its faces.
    fn keep(&mut self, device: &wgpu::Device, source: &Arc<Evaluated>, parts: &[Vec<Vertex>]) {
        let count = parts.iter().map(Vec::len).sum::<usize>() as u32;
        if count == 0 {
            return;
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh"),
            size: u64::from(count) * size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        let mut offset = 0;
        for part in parts.iter().filter(|p| !p.is_empty()) {
            let bytes: &[u8] = bytemuck::cast_slice(part);
            let end = offset + bytes.len() as u64;
            let mut room = buffer.slice(offset..end).get_mapped_range_mut().expect("a new buffer is mapped");
            room.copy_from_slice(bytes);
            offset = end;
        }
        buffer.unmap();
        let mut swatches = source.swatches.clone();
        swatches.sort_unstable();
        swatches.dedup();
        let (last_used, starts, source_copy) = (self.clock, Vec::new(), source.clone());
        let mesh = GpuMesh { buffer, count, last_used, swatches, starts, source: source_copy, moving: None };
        self.known.insert(key(source), mesh);
    }

    /// Writes some faces of `mesh` over those of `shown`. The faces are sorted.
    pub fn patch(
        &mut self,
        queue: &wgpu::Queue,
        shown: &Arc<Evaluated>,
        mesh: &Mesh,
        normals: Option<&Normals>,
        uvs: Option<&Uvs>,
        faces: &[u32],
    ) {
        self.changes += 1;
        let Some(gpu) = self.known.get_mut(&key(shown)) else { return };
        if gpu.starts.is_empty() {
            let mut next = 0;
            let start = |face: &Face| {
                let start = next;
                next += corners(face.verts.len());
                start
            };
            gpu.starts = mesh.faces.iter().map(start).collect();
        }
        let look = Look { normals, uvs };
        let mut vertices = Vec::new();
        for run in faces.chunk_by(|a, b| b - a < GAP) {
            let (first, last) = (run[0] as usize, run[run.len() - 1] as usize);
            vertices.clear();
            for (face, &swatch) in shown.swatches.iter().enumerate().take(last + 1).skip(first) {
                add_face(&mut vertices, mesh, look, swatch, face);
            }
            let offset = u64::from(gpu.starts[first]) * size_of::<Vertex>() as u64;
            queue.write_buffer(&gpu.buffer, offset, bytemuck::cast_slice(&vertices));
        }
    }

    /// Uses the patched buffer for the mesh that holds the same places from now on.
    pub fn hand_over(&mut self, from: &Arc<Evaluated>, to: &Arc<Evaluated>) {
        self.changes += 1;
        if let Some(mut mesh) = self.known.remove(&key(from)) {
            mesh.source = to.clone();
            self.known.insert(key(to), mesh);
        }
    }

    /// Drops what was patched, so that the mesh is shown as it really is.
    pub fn forget(&mut self, mesh: &Arc<Evaluated>) {
        self.changes += 1;
        self.known.remove(&key(mesh));
    }
}

fn source_faces(source: &Arc<Evaluated>) -> usize {
    source.mesh.faces.len()
}

fn vertices(source: &Evaluated, faces: Range<usize>) -> Vec<Vertex> {
    let look = Look { normals: source.normals.as_ref(), uvs: source.uvs.as_ref() };
    let mut out = Vec::with_capacity(faces.len() * 6);
    faces.for_each(|face| add_face(&mut out, &source.mesh, look, source.swatches[face], face));
    out
}

fn key(mesh: &Arc<Evaluated>) -> usize {
    Arc::as_ptr(mesh) as usize
}

/// Every face fills the same room wherever its points are.
pub(crate) fn corners(verts: usize) -> u32 {
    (verts.saturating_sub(2) * 3) as u32
}

/// What the corners of faces have besides their places.
#[derive(Clone, Copy)]
struct Look<'a> {
    normals: Option<&'a Normals>,
    uvs: Option<&'a Uvs>,
}

fn add_face(out: &mut Vec<Vertex>, mesh: &Mesh, look: Look<'_>, swatch: u16, face: usize) {
    let verts = &mesh.faces[face].verts;
    let flat = mesh.face_normal(face);
    let end = out.len() + corners(verts.len()) as usize;
    each_triangle(mesh, verts, |triangle| {
        for v in triangle {
            let normal = look.normals.map_or(flat, |n| n.at(mesh, face, v));
            let uv = look.uvs.map_or([0.0; 2], |u| u.at(mesh, face, v).to_array());
            let position = mesh.positions[v as usize].to_array();
            out.push(Vertex { position, normal: normal.to_array(), swatch: u32::from(swatch), uv });
        }
    });
    let position = verts.first().map_or([0.0; 3], |&v| mesh.positions[v as usize].to_array());
    out.resize(end, Vertex { position, normal: flat.to_array(), swatch: u32::from(swatch), uv: [0.0; 2] });
}
