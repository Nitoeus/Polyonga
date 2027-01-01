use crate::target::{COLOR_FORMAT, DEPTH_FORMAT, SAMPLES};
use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;

pub const SHADOW_SIZE: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub back: [f32; 4],
    pub sun: [f32; 4],
    pub sun_color: [f32; 4],
    pub sky_color: [f32; 4],
    pub ground_color: [f32; 4],
    pub screen: [f32; 4],
    pub grid: [f32; 4],
    pub ground: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SwatchUniform {
    pub color: [f32; 4],
    pub params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub swatch: u32,
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct InstanceData {
    pub model: [[f32; 4]; 4],
    pub normal: [[f32; 4]; 3],
    /// How often the picture repeats.
    pub repeat: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LineData {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub color: [f32; 4],
}

pub struct Pipelines {
    pub shadow: wgpu::RenderPipeline,
    pub mesh: wgpu::RenderPipeline,
    /// See-through surfaces that show their back or their front.
    pub glass: [wgpu::RenderPipeline; 2],
    /// Faint copies, for normal and for mirrored objects.
    pub ghost: [wgpu::RenderPipeline; 2],
    pub ground: wgpu::RenderPipeline,
    /// Pictures that ignore how deep things are.
    pub sheet: wgpu::RenderPipeline,
    pub line: wgpu::RenderPipeline,
    pub line_on_top: wgpu::RenderPipeline,
    pub globals_layout: wgpu::BindGroupLayout,
    pub surface_layout: wgpu::BindGroupLayout,
    pub cover_layout: wgpu::BindGroupLayout,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

struct Spec<'a> {
    label: &'a str,
    vertex: &'a str,
    /// `None` renders depth only.
    fragment: Option<&'a str>,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    /// Bind groups in use: 1 globals, 2 shadows, 3 pictures.
    groups: usize,
    topology: wgpu::PrimitiveTopology,
    blend: Option<wgpu::BlendState>,
    cull: Option<wgpu::Face>,
    depth_write: bool,
    depth_compare: wgpu::CompareFunction,
}

impl Pipelines {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[uniform_entry(0), uniform_entry(1)],
        });
        let surface_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surface"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let cover_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let build = |spec: Spec<'_>| {
            let groups = [Some(&globals_layout), Some(&surface_layout), Some(&cover_layout)];
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(spec.label),
                bind_group_layouts: &groups[..spec.groups],
                immediate_size: 0,
            });
            let targets = [Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: spec.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(spec.label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(spec.vertex),
                    compilation_options: Default::default(),
                    buffers: spec.buffers,
                },
                primitive: wgpu::PrimitiveState { topology: spec.topology, cull_mode: spec.cull, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(spec.depth_write),
                    depth_compare: Some(spec.depth_compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if spec.fragment.is_some() { SAMPLES } else { 1 },
                    ..Default::default()
                },
                fragment: spec.fragment.map(|entry| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let vertex_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32, 11 => Float32x2];
        let instance_attributes = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32
        ];
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let mesh_buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &vertex_attributes,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<InstanceData>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &instance_attributes,
            }),
        ];
        let line_buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<LineData>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &line_attributes,
        })];
        let blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let line = |label, depth_compare| {
            build(Spec {
                label,
                vertex: "vs_line",
                fragment: Some("fs_line"),
                buffers: &line_buffers,
                groups: 2,
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                blend,
                cull: None,
                depth_write: false,
                depth_compare,
            })
        };
        // The front hides what lies deeper inside of the same object, which cannot be sorted.
        let glass = |label, cull, depth_write| {
            build(Spec {
                label,
                vertex: "vs_glass",
                fragment: Some("fs_glass"),
                buffers: &mesh_buffers,
                groups: 3,
                topology: wgpu::PrimitiveTopology::TriangleList,
                blend,
                cull: Some(cull),
                depth_write,
                depth_compare: wgpu::CompareFunction::Less,
            })
        };
        let ghost = |cull| {
            build(Spec {
                label: "ghost",
                vertex: "vs_ghost",
                fragment: Some("fs_ghost"),
                buffers: &mesh_buffers,
                groups: 2,
                topology: wgpu::PrimitiveTopology::TriangleList,
                blend,
                cull: Some(cull),
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Less,
            })
        };
        Self {
            shadow: build(Spec {
                label: "shadow",
                vertex: "vs_shadow",
                fragment: None,
                buffers: &mesh_buffers,
                groups: 1,
                topology: wgpu::PrimitiveTopology::TriangleList,
                blend: None,
                cull: None,
                depth_write: true,
                depth_compare: wgpu::CompareFunction::Less,
            }),
            mesh: build(Spec {
                label: "mesh",
                vertex: "vs_mesh",
                fragment: Some("fs_mesh"),
                buffers: &mesh_buffers,
                groups: 3,
                topology: wgpu::PrimitiveTopology::TriangleList,
                blend: None,
                cull: None,
                depth_write: true,
                depth_compare: wgpu::CompareFunction::Less,
            }),
            ground: build(Spec {
                label: "ground",
                vertex: "vs_ground",
                fragment: Some("fs_ground"),
                buffers: &[],
                groups: 2,
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                blend,
                cull: None,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Less,
            }),
            sheet: build(Spec {
                label: "sheet",
                vertex: "vs_sheet",
                fragment: Some("fs_sheet"),
                buffers: &line_buffers,
                groups: 3,
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                blend,
                cull: None,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Always,
            }),
            glass: [glass("glass back", wgpu::Face::Front, false), glass("glass front", wgpu::Face::Back, true)],
            ghost: [ghost(wgpu::Face::Back), ghost(wgpu::Face::Front)],
            line: line("line", wgpu::CompareFunction::LessEqual),
            line_on_top: line("line on top", wgpu::CompareFunction::Always),
            globals_layout,
            surface_layout,
            cover_layout,
        }
    }
}
