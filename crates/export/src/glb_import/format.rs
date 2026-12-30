//! The parts of a glTF file that are read, by their names in the file.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Declares lists and settings that files may leave out.
macro_rules! parts {
    ($($name:ident { $($field:ident : $ty:ty),* $(,)? })*) => {$(
        #[derive(Clone, Debug, Default, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $name { $(pub $field: $ty),* }
    )*};
}

parts! {
    Gltf {
        extensions_required: Vec<String>,
        scene: usize,
        scenes: Vec<Scene>,
        nodes: Vec<Node>,
        meshes: Vec<MeshPart>,
        materials: Vec<Material>,
        textures: Vec<TexturePart>,
        images: Vec<ImagePart>,
        accessors: Vec<Accessor>,
        buffer_views: Vec<View>,
        skins: Vec<Skin>,
        animations: Vec<Animation>,
    }
    Scene { nodes: Vec<usize> }
    Node {
        name: String,
        children: Vec<usize>,
        mesh: Option<usize>,
        skin: Option<usize>,
        matrix: Option<[f32; 16]>,
        translation: Option<[f32; 3]>,
        rotation: Option<[f32; 4]>,
        scale: Option<[f32; 3]>,
        extras: Value,
    }
    MeshPart { name: String, primitives: Vec<Primitive> }
    Primitive {
        attributes: BTreeMap<String, usize>,
        indices: Option<usize>,
        material: Option<usize>,
        mode: Option<u32>,
        targets: Vec<Value>,
    }
    Material {
        name: String,
        pbr_metallic_roughness: Surface,
        normal_texture: Option<TextureUse>,
        occlusion_texture: Option<TextureUse>,
        emissive_texture: Option<TextureUse>,
        emissive_factor: [f32; 3],
        alpha_mode: String,
        alpha_cutoff: Option<f32>,
        extensions: Value,
    }
    Surface {
        base_color_factor: Option<[f32; 4]>,
        base_color_texture: Option<TextureUse>,
        metallic_factor: Option<f32>,
        roughness_factor: Option<f32>,
        metallic_roughness_texture: Option<TextureUse>,
    }
    TextureUse { index: usize, tex_coord: usize, extensions: Value }
    TexturePart { source: Option<usize> }
    ImagePart { name: String, buffer_view: Option<usize> }
    Accessor {
        buffer_view: Option<usize>,
        byte_offset: usize,
        component_type: u32,
        normalized: bool,
        count: usize,
        r#type: String,
        sparse: Option<Value>,
    }
    View { buffer: usize, byte_offset: usize, byte_length: usize, byte_stride: Option<usize> }
    Skin { name: String, joints: Vec<usize>, inverse_bind_matrices: Option<usize> }
    Animation { name: String, channels: Vec<Channel>, samplers: Vec<Sampler>, extras: Value }
    Channel { sampler: usize, target: Target }
    Target { node: Option<usize>, path: String }
    Sampler { input: usize, output: usize, interpolation: String }
}
