struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // Points towards the camera; used instead of `eye` when w is 1 (orthographic).
    back: vec4<f32>,
    // xyz: direction, w: strength of highlights
    sun: vec4<f32>,
    // w: strength of the light from the camera
    sun_color: vec4<f32>,
    // Light from above and from below.
    sky_color: vec4<f32>,
    ground_color: vec4<f32>,
    // xy: size in pixels, z: line width scale, w: shadow texel size
    screen: vec4<f32>,
    // rgb: line color, a: grid strength
    grid: vec4<f32>,
    // xy: grid center, z: fade radius, w: shadow strength on the ground
    ground: vec4<f32>,
}

struct Swatch {
    color: vec4<f32>,  // linear rgb, roughness
    params: vec4<f32>, // metallic, emissive, opacity
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<uniform> palette: array<Swatch, 256>;
@group(1) @binding(1) var shadow_map: texture_depth_2d;
@group(1) @binding(2) var shadow_sampler: sampler_comparison;
// Colors are already multiplied by their opacity.
@group(2) @binding(0) var cover: texture_2d<f32>;
@group(2) @binding(1) var cover_sampler: sampler;

struct MeshIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) swatch: u32,
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
    @location(7) n0: vec4<f32>,
    @location(8) n1: vec4<f32>,
    @location(9) n2: vec4<f32>,
    @location(10) repeat: f32,
    @location(11) uv: vec2<f32>,
}

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) swatch: u32,
    @location(3) uv: vec2<f32>,
}

fn world_position(in: MeshIn) -> vec4<f32> {
    return mat4x4<f32>(in.m0, in.m1, in.m2, in.m3) * vec4<f32>(in.position, 1.0);
}

fn opacity(swatch: u32) -> f32 {
    return palette[min(swatch, 255u)].params.z;
}

// All corners of a face have the same color, so this makes the whole face vanish.
const NOWHERE = vec4<f32>(0.0, 0.0, 2.0, 1.0);

@vertex
fn vs_shadow(in: MeshIn) -> @builtin(position) vec4<f32> {
    if (opacity(in.swatch) < 0.5) { return NOWHERE; }
    return g.light_view_proj * world_position(in);
}

@vertex
fn vs_mesh(in: MeshIn) -> MeshOut {
    var out = mesh_corner(in);
    if (opacity(in.swatch) < 1.0) { out.clip = NOWHERE; }
    return out;
}

@vertex
fn vs_glass(in: MeshIn) -> MeshOut {
    var out = mesh_corner(in);
    if (opacity(in.swatch) >= 1.0) { out.clip = NOWHERE; }
    return out;
}

fn mesh_corner(in: MeshIn) -> MeshOut {
    var out: MeshOut;
    let world = world_position(in);
    out.clip = g.view_proj * world;
    out.world = world.xyz;
    out.normal = normalize(mat3x3<f32>(in.n0.xyz, in.n1.xyz, in.n2.xyz) * in.normal);
    out.swatch = in.swatch;
    out.uv = in.uv * in.repeat;
    return out;
}

fn sun_light(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let p = g.light_view_proj * vec4<f32>(world + normal * 0.012, 1.0);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let depth = clamp(p.z, 0.0, 1.0) - 0.0008;
    var sum = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let offset = vec2<f32>(f32(x), f32(y)) * g.screen.w * 1.2;
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, depth);
        }
    }
    let outside = any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0));
    return select(sum / 9.0, 1.0, outside);
}

// Lit color, and how much of it is a highlight.
fn lit(in: MeshOut) -> vec4<f32> {
    let swatch = palette[min(in.swatch, 255u)];
    let picture = textureSample(cover, cover_sampler, in.uv);
    let base = picture.rgb + swatch.color.rgb * (1.0 - picture.a);
    let n = normalize(in.normal);
    let view = select(normalize(g.eye.xyz - in.world), g.back.xyz, g.back.w > 0.5);
    let facing = max(dot(n, g.sun.xyz), 0.0);
    let sun = facing * sun_light(in.world, n);

    // Cool light from the sky, warm bounce from the ground.
    let sky = mix(g.ground_color.rgb, g.sky_color.rgb, n.y * 0.5 + 0.5);
    // A little darker near the ground, which hints at contact.
    let contact = mix(0.86, 1.0, smoothstep(0.0, 0.35, in.world.y));
    // Only shows where the sun does not.
    let fill = g.sky_color.rgb * g.sun_color.w * max(dot(n, view), 0.0) * (1.0 - sun);
    var color = base * (sky * contact + g.sun_color.rgb * sun + fill);

    let halfway = normalize(view + g.sun.xyz);
    let gloss = 1.0 - swatch.color.a;
    let highlight = pow(max(dot(n, halfway), 0.0), mix(8.0, 90.0, gloss)) * gloss * sun * g.sun.w;
    let shine = mix(vec3<f32>(0.35), base * 1.4, swatch.params.x) * highlight;
    color += shine;
    // Fake reflection so metals do not look flat.
    let mirrored = reflect(-view, n).y * 0.5 + 0.5;
    color *= mix(1.0, 0.6 + 0.75 * smoothstep(0.2, 0.95, mirrored), swatch.params.x);
    color += base * swatch.params.y;

    return vec4<f32>(color, max(shine.r, max(shine.g, shine.b)));
}

@fragment
fn fs_mesh(in: MeshOut) -> @location(0) vec4<f32> {
    return vec4<f32>(lit(in).rgb, 1.0);
}

// Highlights stay visible on clear glass.
@fragment
fn fs_glass(in: MeshOut) -> @location(0) vec4<f32> {
    let color = lit(in);
    let alpha = min(opacity(in.swatch) + color.a, 1.0);
    return vec4<f32>(color.rgb * alpha, alpha);
}

// Faint copies of a model in one color.

struct GhostOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
}

@vertex
fn vs_ghost(in: MeshIn) -> GhostOut {
    var out: GhostOut;
    let world = world_position(in);
    out.clip = g.view_proj * world;
    // The model wins where both are at the same place.
    out.clip.z += 0.0006 * out.clip.w;
    out.world = world.xyz;
    out.normal = normalize(mat3x3<f32>(in.n0.xyz, in.n1.xyz, in.n2.xyz) * in.normal);
    out.color = vec4<f32>(in.n0.w, in.n1.w, in.n2.w, in.repeat);
    return out;
}

// Stronger at the rim, which shows the form.
@fragment
fn fs_ghost(in: GhostOut) -> @location(0) vec4<f32> {
    let view = select(normalize(g.eye.xyz - in.world), g.back.xyz, g.back.w > 0.5);
    let facing = clamp(dot(normalize(in.normal), view), 0.0, 1.0);
    let alpha = in.color.a * mix(1.0, 0.55, facing);
    return vec4<f32>(in.color.rgb * alpha, alpha);
}

// Ground: grid lines and shadows on a transparent plane.

struct GroundOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
}

@vertex
fn vs_ground(@builtin(vertex_index) i: u32) -> GroundOut {
    var out: GroundOut;
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let p = g.ground.xy + corner * g.ground.z;
    out.world = vec3<f32>(p.x, 0.0, p.y);
    out.clip = g.view_proj * vec4<f32>(out.world, 1.0);
    return out;
}

fn grid_line(p: vec2<f32>, spacing: f32) -> f32 {
    let q = p / spacing;
    let width = fwidth(q);
    let d = abs(fract(q - 0.5) - 0.5) / max(width, vec2<f32>(1e-5));
    // Fade out before the lines get denser than the pixels.
    let dense = clamp(max(width.x, width.y) * 2.5, 0.0, 1.0);
    return (1.0 - min(min(d.x, d.y), 1.0)) * (1.0 - dense);
}

@fragment
fn fs_ground(in: GroundOut) -> @location(0) vec4<f32> {
    let p = in.world.xz;
    let distance = length(p - g.ground.xy) / g.ground.z;
    let fade = 1.0 - smoothstep(0.35, 1.0, distance);
    let lines = max(grid_line(p, 1.0) * 0.55, grid_line(p, 5.0)) * g.grid.a * fade;
    let shadow = (1.0 - sun_light(in.world, vec3<f32>(0.0, 1.0, 0.0))) * g.ground.w * fade;
    let alpha = lines + shadow * (1.0 - lines);
    // Premultiplied: the shadow part is black.
    return vec4<f32>(g.grid.rgb * lines, alpha);
}

// Flat pictures: center with opacity, and the ways to the right and to the upper edge.

struct SheetOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) opacity: f32,
}

@vertex
fn vs_sheet(
    @builtin(vertex_index) i: u32,
    @location(0) center: vec4<f32>,
    @location(1) right: vec4<f32>,
    @location(2) up: vec4<f32>,
) -> SheetOut {
    var out: SheetOut;
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    out.clip = g.view_proj * vec4<f32>(center.xyz + right.xyz * corner.x + up.xyz * corner.y, 1.0);
    out.uv = vec2<f32>(corner.x, -corner.y) * 0.5 + 0.5;
    out.opacity = center.w;
    return out;
}

@fragment
fn fs_sheet(in: SheetOut) -> @location(0) vec4<f32> {
    // Pictures on models repeat, which would mix the opposite edges here.
    let edge = 0.5 / vec2<f32>(textureDimensions(cover));
    return textureSample(cover, cover_sampler, clamp(in.uv, edge, 1.0 - edge)) * in.opacity;
}

// Lines with a constant width in pixels. A line without length draws a square dot.

struct LineIn {
    @location(0) a: vec4<f32>, // xyz, width
    @location(1) b: vec4<f32>, // xyz
    @location(2) color: vec4<f32>,
}

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_line(@builtin(vertex_index) i: u32, in: LineIn) -> LineOut {
    var out: LineOut;
    out.color = in.color;
    var a = g.view_proj * vec4<f32>(in.a.xyz, 1.0);
    var b = g.view_proj * vec4<f32>(in.b.xyz, 1.0);
    // Cut the line at the near plane; dividing by a negative w would mirror it.
    if (a.z < 0.0 && b.z < 0.0) {
        out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    if (a.z < 0.0) { a = mix(a, b, a.z / (a.z - b.z)); }
    if (b.z < 0.0) { b = mix(b, a, b.z / (b.z - a.z)); }
    let half_size = g.screen.xy * 0.5;
    var along = (b.xy / b.w - a.xy / a.w) * half_size;
    let span = length(along);
    along = select(vec2<f32>(1.0, 0.0), along / max(span, 1e-6), span > 1e-3);
    let across = vec2<f32>(-along.y, along.x);
    let end = f32(i & 1u);
    let side = f32(i >> 1u) * 2.0 - 1.0;
    let width = in.a.w * g.screen.z * 0.5;
    let p = mix(a, b, end);
    let offset = (across * side + along * (end * 2.0 - 1.0)) * width / half_size;
    // Slightly closer to the camera than the surface below it.
    out.clip = vec4<f32>(p.xy + offset * p.w, p.z - 0.0004 * p.w, p.w);
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb * in.color.a, in.color.a);
}
