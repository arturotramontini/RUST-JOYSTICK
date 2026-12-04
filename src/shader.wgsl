struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

// --- Pipeline 1: Linee 3D (griglia e assi) ---
struct LineVertexInput {
    @location(0) world_pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(in: LineVertexInput) -> LineVertexOutput {
    var out: LineVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.world_pos, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_line(in: LineVertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}

// --- Pipeline 2: Sfere 3D istanziate (pallino giocatore, marker) ---
struct MeshVertexInput {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
};

struct SphereInstance {
    @location(2) pos_and_radius: vec4<f32>,
    @location(3) color: vec4<f32>,
};

struct MeshVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_sphere(v: MeshVertexInput, inst: SphereInstance) -> MeshVertexOutput {
    let center = inst.pos_and_radius.xyz;
    let radius = inst.pos_and_radius.w;
    let world_pos = center + v.local_pos * radius;

    var out: MeshVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(v.local_normal);
    out.color = inst.color;
    return out;
}

@fragment
fn fs_sphere(in: MeshVertexOutput) -> @location(0) vec4<f32> {
    let light_dir = normalize(vec3<f32>(0.45, 0.85, 0.55));
    let n = normalize(in.world_normal);
    let ndotl = max(dot(n, light_dir), 0.0);
    let shade = 0.35 + 0.65 * ndotl;
    return vec4<f32>(in.color.rgb * shade, in.color.a);
}
