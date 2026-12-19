struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sky_params: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(1) @binding(2)
var asteroid_atlas_tex: texture_2d<f32>;
@group(1) @binding(3)
var asteroid_atlas_sampler: sampler;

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

// --- Contorno organico tondo-irregolare con bordo sfumato condiviso da terreno e griglia ---
fn ground_hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn ground_noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = ground_hash21(i);
    let b = ground_hash21(i + vec2<f32>(1.0, 0.0));
    let c = ground_hash21(i + vec2<f32>(0.0, 1.0));
    let d = ground_hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn ground_edge_alpha(xz: vec2<f32>) -> f32 {
    let r = length(xz);
    let a = atan2(xz.y, xz.x);
    // Profilo tondo irregolare organico (la cupola esterna r=45 m resta sempre su terreno pieno)
    let wobble = 2.6 * sin(a * 2.0 + 0.55)
        + 2.1 * cos(a * 3.0 - 1.10)
        + 1.5 * sin(a * 5.0 + 2.30)
        + 0.9 * cos(a * 7.0 - 0.40)
        + 0.55 * sin(a * 11.0 + 1.70);
    let n_edge = (ground_noise2(xz * 0.095 + vec2<f32>(3.1, 7.4)) - 0.5) * 3.2;
    let outer_r = 55.0 + wobble * 0.68 + n_edge;
    let fade_w = 8.0 + 1.4 * sin(a * 4.0 + 0.8);
    let inner_r = max(45.5, outer_r - fade_w);
    return 1.0 - smoothstep(inner_r, outer_r, r);
}

struct GridVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world_pos: vec3<f32>,
};

@vertex
fn vs_grid(in: LineVertexInput) -> GridVertexOutput {
    var out: GridVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.world_pos, 1.0);
    out.color = in.color;
    out.world_pos = in.world_pos;
    return out;
}

@fragment
fn fs_grid(in: GridVertexOutput) -> @location(0) vec4<f32> {
    let edge_a = ground_edge_alpha(in.world_pos.xz);
    if (edge_a < 0.004) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * edge_a);
}

// --- Pipeline 2: Sfere 3D istanziate (pallino giocatore, marker) ---
struct MeshVertexInput {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
};

struct SphereInstance {
    @location(2) pos_and_radius: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) yaw_and_pad: vec4<f32>,
};

struct MeshVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) emissive_flag: f32,
    @location(4) fixed_color: f32,
    @location(5) local_pos: vec3<f32>,
    @location(6) scorch: f32,
};

struct ScorchOut {
    albedo: vec3<f32>,
    ember: vec3<f32>,
    spec_mul: f32,
};

fn scorch_pattern(p: vec3<f32>) -> f32 {
    // Pattern 3D giroide a doppia frequenza per macchie di bruciatura/fuliggine organiche
    let g1 = dot(
        sin(p * 4.7 + vec3<f32>(0.4, 1.7, 2.9)),
        cos(p.yzx * 4.3 + vec3<f32>(1.1, 2.3, 0.7)),
    );
    let g2 = dot(
        sin(p * 9.8 + vec3<f32>(2.1, 0.3, 1.4)),
        cos(p.zxy * 9.1 + vec3<f32>(0.5, 1.9, 2.7)),
    );
    return clamp(0.50 + 0.22 * g1 + 0.11 * g2, 0.0, 1.0);
}

fn apply_scorch(base_albedo: vec3<f32>, local_pos: vec3<f32>, scorch: f32) -> ScorchOut {
    var out: ScorchOut;
    out.albedo = base_albedo;
    out.ember = vec3<f32>(0.0, 0.0, 0.0);
    out.spec_mul = 1.0;
    if (scorch <= 0.001) {
        return out;
    }

    let pat = scorch_pattern(local_pos);
    let luma = dot(base_albedo, vec3<f32>(0.299, 0.587, 0.114));

    // 1. Tinta "tostata / affumicata" progressiva su tutto lo scafo
    let toasted_col = vec3<f32>(0.34, 0.17, 0.07) * (0.42 + 0.58 * clamp(luma, 0.0, 1.2));
    var col = mix(base_albedo, toasted_col, clamp(scorch * 0.62, 0.0, 0.68));

    // 2. Macchie scure di fuliggine / carbonizzazione che si estendono colpo dopo colpo
    let char_mask = smoothstep(
        0.92 - scorch * 0.88,
        1.14 - scorch * 0.60,
        pat + scorch * 0.24,
    );
    let soot_col = vec3<f32>(0.075, 0.050, 0.040);
    col = mix(col, soot_col, char_mask * (0.55 + 0.40 * scorch));

    // 3. Leggero bordo caldo di brace lungo le bruciature sui bersagli molto colpiti
    let edge = char_mask * (1.0 - char_mask) * 4.0;
    let hot_spots = smoothstep(0.82, 0.98, pat);
    let ember_k = smoothstep(0.28, 0.92, scorch);
    let ember = vec3<f32>(1.0, 0.30, 0.04) * ((edge * 0.55 + hot_spots * 0.65) * ember_k * 0.38);

    out.albedo = col;
    out.ember = ember;
    out.spec_mul = 1.0 - char_mask * 0.85;
    return out;
}

@vertex
fn vs_sphere(v: MeshVertexInput, inst: SphereInstance) -> MeshVertexOutput {
    let center = inst.pos_and_radius.xyz;
    let radius = inst.pos_and_radius.w;
    let yaw = inst.yaw_and_pad.x;
    let is_emissive = inst.yaw_and_pad.y > 0.5;
    let pitch = inst.yaw_and_pad.w;
    let cp = cos(pitch);
    let sp = sin(pitch);
    let c = cos(yaw);
    let s = sin(yaw);

    // Prima applica l'eventuale pitch attorno a X (es. tronco di piramide Sonda rivolto verso la torretta), poi yaw attorno a Y
    let p_pos = vec3<f32>(
        v.local_pos.x,
        v.local_pos.y * cp - v.local_pos.z * sp,
        v.local_pos.y * sp + v.local_pos.z * cp,
    );
    let p_norm = vec3<f32>(
        v.local_normal.x,
        v.local_normal.y * cp - v.local_normal.z * sp,
        v.local_normal.y * sp + v.local_normal.z * cp,
    );

    let rot_pos = vec3<f32>(
        p_pos.x * c - p_pos.z * s,
        p_pos.y,
        p_pos.x * s + p_pos.z * c,
    );
    var rot_normal = vec3<f32>(
        p_norm.x * c - p_norm.z * s,
        p_norm.y,
        p_norm.x * s + p_norm.z * c,
    );
    if (is_emissive) {
        rot_normal = normalize(vec3<f32>(-0.65, 0.85, 0.45));
    }
    let world_pos = center + rot_pos * radius;

    var out: MeshVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(rot_normal);
    out.color = inst.color;
    out.world_pos = world_pos;
    out.emissive_flag = select(0.0, 1.0, is_emissive);
    out.fixed_color = inst.yaw_and_pad.z;
    out.local_pos = v.local_pos;
    out.scorch = clamp(-inst.yaw_and_pad.y, 0.0, 1.0);
    return out;
}

@fragment
fn fs_sphere(in: MeshVertexOutput) -> @location(0) vec4<f32> {
    // Luce principale in alto a sinistra + luce di riempimento tenue opposta
    let key_dir = normalize(vec3<f32>(-0.65, 0.85, 0.45));
    let fill_dir = normalize(vec3<f32>(0.70, 0.25, -0.55));
    let n = normalize(in.world_normal);
    let key = max(dot(n, key_dir), 0.0);
    let fill = max(dot(n, fill_dir), 0.0);

    if (in.fixed_color >= 19.5) {
        // Nubi volumetriche procedurali FBM (stile nebulose) per vampata di fuoco [20..39) e fumo [40..59)
        let is_smoke = in.fixed_color >= 39.5;
        let seed = select(in.fixed_color - 20.0, in.fixed_color - 40.0, is_smoke);
        let view_dir = normalize(camera.camera_pos.xyz - in.world_pos);
        let ndotv = clamp(dot(n, view_dir), 0.0, 1.0);
        let lp = in.local_pos;
        let p = vec2<f32>(lp.x + lp.z * 0.65, lp.y - lp.z * 0.55) * 2.15;
        let s_off = vec2<f32>(seed * 3.17, seed * 1.93);
        let q = vec2<f32>(
            sky_fbm2(p + s_off),
            sky_fbm2(p - s_off.yx + vec2<f32>(3.7, 2.1)),
        );
        let cloud = sky_fbm2(p * 1.45 + q * 1.35 + s_off * 0.45);
        if (is_smoke) {
            let radial = pow(ndotv, 1.95);
            let density = smoothstep(0.18, 0.85, radial * (0.32 + 1.15 * cloud));
            let alpha = clamp(density * in.color.a * 0.56, 0.0, 0.62);
            if (alpha < 0.015) {
                discard;
            }
            let puff_lit = 0.62 + 0.38 * key + 0.14 * fill;
            return vec4<f32>(in.color.rgb * puff_lit, alpha);
        } else {
            let radial = pow(ndotv, 1.45);
            let density = smoothstep(0.16, 0.80, radial * (0.42 + 1.02 * cloud));
            let alpha = clamp(density * in.color.a * 0.94, 0.0, 0.95);
            if (alpha < 0.015) {
                discard;
            }
            let core = smoothstep(0.42, 0.90, radial * (0.58 + 0.72 * cloud));
            let core_tint = mix(in.color.rgb, vec3<f32>(1.0, 0.99, 0.97), 0.72);
            let rgb = mix(in.color.rgb, core_tint, core * 0.75) * (1.15 + 0.55 * core);
            return vec4<f32>(rgb, alpha);
        }
    }

    if (in.fixed_color >= 9.5) {
        let lp = normalize(in.local_pos + vec3<f32>(1e-5, 1e-5, 1e-5));
        let u = atan2(lp.z, lp.x) / 6.2831853 + 0.5;
        let v = acos(clamp(lp.y, -1.0, 1.0)) / 3.14159265;
        let idx = clamp(i32(in.fixed_color - 10.0 + 0.5), 0, 3);
        let qx = f32(idx % 2) * 0.5;
        let qy = f32(idx / 2) * 0.5;
        let atlas_uv = vec2<f32>(qx + fract(u) * 0.495 + 0.0025, qy + fract(v) * 0.495 + 0.0025);
        let tex_rgb = textureSample(asteroid_atlas_tex, asteroid_atlas_sampler, atlas_uv).rgb;
        let shade = 0.35 + 0.50 * key + 0.15 * fill;
        return vec4<f32>(in.color.rgb * (0.45 + 1.35 * tex_rgb) * shade, in.color.a);
    }

    if (camera.camera_pos.w > 0.5) {
        let to_cam = camera.camera_pos.xyz - in.world_pos;
        let dist = length(to_cam);
        let depth_t = clamp((dist - 14.0) / 96.0, 0.0, 1.0);
        let near_k = pow(1.0 - depth_t, 1.4);
        let fog_col = vec3<f32>(0.045, 0.095, 0.135);

        if (in.fixed_color >= 0.5) {
            // Bersagli: mantengono la propria tinta naturale (con eventuale bruciacchiatura da colpi incassati)
            // e forte escursione di luminosità tra vicini alla camera (~1.35x) e lontani sul retro (~0.30x) + nebbia
            let sc = apply_scorch(in.color.rgb, in.local_pos, in.scorch);
            var base_shade = 0.58 + 0.30 * key + 0.12 * fill;
            if (in.fixed_color > 2.5) {
                base_shade = 0.76 + 0.24 * key;
            } else if (in.fixed_color > 1.5) {
                base_shade = 0.68 + 0.26 * key + 0.06 * fill;
            }
            let depth_lum = 0.30 + 1.08 * near_k;
            let deep_space_t = clamp((dist - 105.0) / 160.0, 0.0, 1.0);
            let eff_lum = mix(depth_lum, 0.82, deep_space_t);
            let lit_rgb = sc.albedo * (base_shade * eff_lum) + sc.ember;
            let fog_strength = select(0.50, 0.28, in.fixed_color > 1.5) * (1.0 - deep_space_t * 0.78);
            return vec4<f32>(mix(lit_rgb, fog_col, depth_t * fog_strength), in.color.a);
        }

        // Torretta, cilindri e altri oggetti: forte luce camera + riflesso speculare + nebbia di profondità
        let view_dir = to_cam / max(dist, 0.001);
        let ndotv = max(dot(n, view_dir), 0.0);
        let cam_diff = ndotv * (0.14 + 1.20 * near_k);
        let spec = pow(ndotv, 16.0) * (0.10 + 0.90 * near_k);

        var lit_rgb = in.color.rgb;
        if (in.emissive_flag < 0.5) {
            let shade = 0.20 + 0.20 * key + 0.08 * fill + 0.96 * cam_diff;
            lit_rgb = in.color.rgb * shade + vec3<f32>(1.0, 0.97, 0.90) * (spec * 0.52);
        }
        let eff_fog = depth_t * select(0.72, 0.28, in.emissive_flag > 0.5);
        return vec4<f32>(mix(lit_rgb, fog_col, eff_fog), in.color.a);
    }

    let sc = apply_scorch(in.color.rgb, in.local_pos, in.scorch);
    if (in.fixed_color > 2.5) {
        let shade = 0.76 + 0.24 * key;
        return vec4<f32>(sc.albedo * shade + sc.ember, in.color.a);
    }
    if (in.fixed_color > 1.5) {
        let shade = 0.68 + 0.26 * key + 0.06 * fill;
        return vec4<f32>(sc.albedo * shade + sc.ember, in.color.a);
    }

    let shade = 0.58 + 0.30 * key + 0.12 * fill;
    return vec4<f32>(sc.albedo * shade + sc.ember, in.color.a);
}

@fragment
fn fs_dome(in: MeshVertexOutput) -> @location(0) vec4<f32> {
    // Illuminazione morbida bilaterale per la mezza cupola trasparente vista dall'interno
    let key_dir = normalize(vec3<f32>(-0.65, 0.85, 0.45));
    let n = normalize(in.world_normal);
    let ndotl = abs(dot(n, key_dir));
    let shade = 0.72 + 0.28 * ndotl;
    return vec4<f32>(in.color.rgb * shade, in.color.a);
}

// --- Pipeline 3: Cilindri 3D istanziati (puntatore direzionale) ---
struct CylinderInstance {
    @location(2) start_and_radius: vec4<f32>,
    @location(3) end_and_pad: vec4<f32>,
    @location(4) color: vec4<f32>,
};

@vertex
fn vs_cylinder(v: MeshVertexInput, inst: CylinderInstance) -> MeshVertexOutput {
    let start_pos = inst.start_and_radius.xyz;
    let is_solid_shaded = inst.start_and_radius.w < 0.0;
    let r_start = abs(inst.start_and_radius.w);
    let end_pos = inst.end_and_pad.xyz;
    let is_emissive = inst.end_and_pad.w < 0.0;
    let raw_r_end = abs(inst.end_and_pad.w);
    let r_end = select(r_start, raw_r_end, raw_r_end > 0.0);
    let delta = end_pos - start_pos;
    let len = max(length(delta), 0.0001);
    let dir = delta / len;

    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(dir.y) > 0.92) {
        up_ref = vec3<f32>(0.0, 0.0, 1.0);
    }
    // Base destrorsa (det = +1): tangent = destra, dir = avanti, bitangent = alto
    let tangent = normalize(cross(dir, up_ref));
    let bitangent = cross(tangent, dir);

    let r = mix(r_start, r_end, v.local_pos.y);
    let slope = (r_start - r_end) / len;
    let adj_ny = v.local_normal.y + slope * (1.0 - abs(v.local_normal.y));

    let world_pos = start_pos
        + dir * (v.local_pos.y * len)
        + (tangent * v.local_pos.x + bitangent * v.local_pos.z) * r;
    var world_normal = normalize(
        tangent * v.local_normal.x + dir * adj_ny + bitangent * v.local_normal.z
    );

    // Colore distinto per ciascuna delle 6 facce del naso, pieno illuminato (tubo/G2) o emissivo (laser)
    var face_rgb = inst.color.rgb;
    if (is_emissive) {
        world_normal = normalize(vec3<f32>(-0.65, 0.85, 0.45));
    } else if (is_solid_shaded) {
        face_rgb = inst.color.rgb;
    } else if (inst.color.r > 0.5) {
        // Corpo (parallelepipedo)
        if (v.local_normal.z > 0.5) {
            face_rgb = vec3<f32>(1.00, 0.52, 0.14); // Superiore: arancione
        } else if (v.local_normal.z < -0.5) {
            face_rgb = vec3<f32>(0.68, 0.30, 0.92); // Inferiore: viola
        } else if (v.local_normal.x > 0.5) {
            face_rgb = vec3<f32>(0.22, 0.82, 0.42); // Lato destro: verde
        } else if (v.local_normal.x < -0.5) {
            face_rgb = vec3<f32>(0.22, 0.58, 0.98); // Lato sinistro: azzurro
        } else if (v.local_normal.y < -0.5) {
            face_rgb = vec3<f32>(0.92, 0.24, 0.26); // Posteriore: rosso
        } else {
            face_rgb = vec3<f32>(0.96, 0.85, 0.20); // Anteriore: giallo
        }
    } else {
        // Punta (piramide tronca)
        if (v.local_normal.z > 0.5) {
            face_rgb = vec3<f32>(0.92, 0.78, 0.22); // Superiore: giallo ocra
        } else if (v.local_normal.z < -0.5) {
            face_rgb = vec3<f32>(0.76, 0.22, 0.58); // Inferiore: magenta
        } else if (v.local_normal.x > 0.5) {
            face_rgb = vec3<f32>(0.18, 0.76, 0.74); // Lato destro: turchese
        } else if (v.local_normal.x < -0.5) {
            face_rgb = vec3<f32>(0.42, 0.44, 0.92); // Lato sinistro: indaco
        } else if (v.local_normal.y < -0.5) {
            face_rgb = vec3<f32>(0.50, 0.54, 0.60); // Posteriore: grigio
        } else {
            face_rgb = vec3<f32>(0.24, 0.27, 0.33); // Punta anteriore: antracite
        }
    }

    var out: MeshVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = world_normal;
    out.color = vec4<f32>(face_rgb, inst.color.a);
    out.world_pos = world_pos;
    out.emissive_flag = select(0.0, 1.0, is_emissive);
    out.fixed_color = 0.0;
    out.local_pos = v.local_pos;
    out.scorch = 0.0;
    return out;
}

// --- Pipeline 4: Terreno texturizzato 128x128 (erba / sabbia / terriccio) ---
@group(1) @binding(0)
var albedo_tex: texture_2d<f32>;
@group(1) @binding(1)
var albedo_sampler: sampler;

struct GroundVertexInput {
    @location(0) world_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

struct GroundVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_pos: vec3<f32>,
};

@vertex
fn vs_ground(in: GroundVertexInput) -> GroundVertexOutput {
    var out: GroundVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.world_pos, 1.0);
    out.uv = in.uv;
    out.world_pos = in.world_pos;
    return out;
}

@fragment
fn fs_ground(in: GroundVertexOutput) -> @location(0) vec4<f32> {
    let edge_a = ground_edge_alpha(in.world_pos.xz);
    if (edge_a < 0.004) {
        discard;
    }

    // Doppia scala per evitare ripetizioni visibili anche da lontano
    let tex_detail = textureSample(albedo_tex, albedo_sampler, in.uv);
    let tex_macro = textureSample(
        albedo_tex,
        albedo_sampler,
        in.uv * 0.23 + vec2<f32>(0.37, 0.71),
    );
    var col = mix(tex_detail.rgb, tex_macro.rgb, 0.32);
    let out_a = edge_a * camera.sky_params.w;

    // Leggera vignettatura morbida lungo il perimetro sfumato esterno alla cupola (r > 44 m)
    let r_xz = length(in.world_pos.xz);
    let edge_shade = 1.0 - clamp((r_xz - 44.0) / 18.0, 0.0, 0.30);
    col = col * edge_shade;

    if (camera.camera_pos.w > 0.5) {
        let to_cam = camera.camera_pos.xyz - in.world_pos;
        let dist = length(to_cam);
        let depth_t = clamp((dist - 14.0) / 96.0, 0.0, 1.0);
        let near_k = pow(1.0 - depth_t, 1.4);
        let shade = 0.18 + 1.08 * near_k;
        let lit = col * shade;
        let fog_t = depth_t * 0.72;
        let fog_col = vec3<f32>(0.045, 0.095, 0.135);
        return vec4<f32>(mix(lit, fog_col, fog_t), out_a);
    }

    return vec4<f32>(col * 0.78, out_a);
}

// --- Pipeline 5: Mesh 3D texturizzate istanziate (oggetti esportati da RUST-TEXTURE) ---
struct TexturedMeshVertexInput {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct TexturedMeshInstance {
    @location(3) pos_and_radius: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) yaw_and_pad: vec4<f32>,
};

struct TexturedMeshVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) fixed_color: f32,
    @location(5) local_pos: vec3<f32>,
    @location(6) scorch: f32,
    @location(7) tread_phase: f32,
    @location(8) face_code: f32,
};

@vertex
fn vs_textured_mesh(
    v: TexturedMeshVertexInput,
    inst: TexturedMeshInstance,
) -> TexturedMeshVertexOutput {
    let center = inst.pos_and_radius.xyz;
    let scale = inst.pos_and_radius.w;
    let yaw = inst.yaw_and_pad.x;
    let is_tread_mode = inst.yaw_and_pad.y >= 1.5;
    let pitch = select(inst.yaw_and_pad.w, 0.0, is_tread_mode);
    let leg_tuck = select(clamp(inst.yaw_and_pad.y, 0.0, 1.0), 0.0, is_tread_mode);
    let leg_factor = clamp((0.30 - v.local_pos.y) / 0.30, 0.0, 1.0);
    let anim_local_pos = vec3<f32>(
        v.local_pos.x,
        v.local_pos.y + leg_tuck * 0.14 * leg_factor,
        v.local_pos.z,
    );
    let cp = cos(pitch);
    let sp = sin(pitch);
    let c = cos(yaw);
    let s = sin(yaw);

    // Stessa convenzione di vs_sphere: pitch attorno a X, poi yaw attorno a Y
    let p_pos = vec3<f32>(
        anim_local_pos.x,
        anim_local_pos.y * cp - anim_local_pos.z * sp,
        anim_local_pos.y * sp + anim_local_pos.z * cp,
    );
    let p_norm = vec3<f32>(
        v.local_normal.x,
        v.local_normal.y * cp - v.local_normal.z * sp,
        v.local_normal.y * sp + v.local_normal.z * cp,
    );

    let rot_pos = vec3<f32>(
        p_pos.x * c - p_pos.z * s,
        p_pos.y,
        p_pos.x * s + p_pos.z * c,
    );
    let rot_normal = vec3<f32>(
        p_norm.x * c - p_norm.z * s,
        p_norm.y,
        p_norm.x * s + p_norm.z * c,
    );
    let world_pos = center + rot_pos * scale;

    var out: TexturedMeshVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = normalize(rot_normal);
    out.color = inst.color;
    out.world_pos = world_pos;
    out.uv = v.uv;
    out.fixed_color = inst.yaw_and_pad.z;
    out.local_pos = v.local_pos;
    out.scorch = clamp(-inst.yaw_and_pad.y, 0.0, 1.0);
    out.tread_phase = select(-1.0, inst.yaw_and_pad.y - 2.0, is_tread_mode);
    out.face_code = select(0.0, inst.yaw_and_pad.w, is_tread_mode);
    return out;
}

// Simulazione procedurale del movimento dei cingoli di Galatto (tasselli + ruote motrici).
// Le coordinate `local_pos` sono nello spazio locale post-rotazione 180° Y (-Z avanti).
fn apply_galatto_treads(
    raw_albedo: vec3<f32>,
    local_pos: vec3<f32>,
    uv: vec2<f32>,
    tread_phase: f32,
) -> vec3<f32> {
    if (tread_phase < 0.0) {
        return raw_albedo;
    }
    // Nella texture di Galatto i cingoli occupano esclusivamente u in [0.50, 1.00], v in [0.50, 0.75]
    if (uv.x < 0.50 || uv.y < 0.50 || uv.y > 0.75) {
        return raw_albedo;
    }

    let z_front = -0.310;
    let z_back = 0.270;
    let y_c = 0.070;
    let r = 0.070;
    let straight_len = z_back - z_front; // 0.580
    let pi = 3.14159265;
    let tau = 6.28318530;
    let loop_len = 2.0 * straight_len + tau * r; // ~1.600

    let y = local_pos.y;
    let z = local_pos.z;

    // Ascissa curvilinea `s` lungo l'anello chiuso del cingolo nel verso di marcia (-Z sopra, +Z sotto)
    var s: f32 = 0.0;
    if (z < z_front) {
        let theta = atan2(z_front - z, y - y_c);
        s = straight_len + r * clamp(theta, 0.0, pi);
    } else if (z > z_back) {
        let theta = atan2(z - z_back, y_c - y);
        s = 2.0 * straight_len + pi * r + r * clamp(theta, 0.0, pi);
    } else if (y >= y_c) {
        s = z_back - z;
    } else {
        s = straight_len + pi * r + (z - z_front);
    }

    // 12 tasselli ben leggibili lungo l'anello, avanzamento sincronizzato (3 tasselli per giro di ruota)
    // così da evitare l'effetto strobo/ruota-di-carro (aliasing temporale a 60 FPS).
    let cleat_u = fract((s / loop_len) * 12.0 - tread_phase * 3.0);
    let groove_mask = smoothstep(0.08, 0.16, cleat_u) * (1.0 - smoothstep(0.64, 0.74, cleat_u));
    let bevel_hi = smoothstep(0.14, 0.20, cleat_u) * (1.0 - smoothstep(0.24, 0.34, cleat_u));

    let abs_x = abs(local_pos.x);
    let dist_from_center = abs(abs_x - 0.420);
    let is_side_wall = dist_from_center > 0.126;

    // Base metallica/gomma scura che mantiene la tonalità dei cingoli di Galatto
    let base_col = mix(raw_albedo, vec3<f32>(0.18, 0.21, 0.25), 0.55);

    if (!is_side_wall) {
        // Superficie del battistrada (sopra, sotto, rulli anteriori e posteriori)
        let center_rib = 1.0 - smoothstep(0.016, 0.026, dist_from_center);
        let shade = 0.36 + 0.92 * groove_mask + 0.38 * bevel_hi + 0.14 * center_rib * groove_mask;
        return base_col * shade;
    }

    // Pareti laterali del cingolo: fascia esterna con maglie scorrevoli + ruote motrici rotanti
    let dy = y - y_c;
    let dz_f = z - z_front;
    let dz_b = z - z_back;
    let dist_f = length(vec2<f32>(dz_f, dy));
    let dist_b = length(vec2<f32>(dz_b, dy));
    let dist_m1 = length(vec2<f32>(z - (-0.115), dy));
    let dist_m2 = length(vec2<f32>(z - 0.075, dy));

    // Distanza dal bordo esterno del cingolo sul fianco
    var edge_dist: f32 = 0.0;
    if (z < z_front) {
        edge_dist = max(r - dist_f, 0.0);
    } else if (z > z_back) {
        edge_dist = max(r - dist_b, 0.0);
    } else {
        edge_dist = min(abs(y - 0.130), abs(y));
    }

    // Bordo del nastro cingolato visibile di profilo
    if (edge_dist < 0.020) {
        let rim_shade = 0.40 + 0.90 * groove_mask + 0.32 * bevel_hi;
        return base_col * rim_shade;
    }

    // Ruote motrici anteriore e posteriore con raggi rotanti sincronizzati
    let min_end_wheel = min(dist_f, dist_b);
    if (min_end_wheel < 0.052) {
        let dz_w = select(dz_b, dz_f, dist_f <= dist_b);
        let ang = atan2(dy, dz_w) - tread_phase * tau;
        let spoke = 0.5 + 0.5 * cos(3.0 * ang);
        let ring = smoothstep(0.038, 0.044, min_end_wheel) * (1.0 - smoothstep(0.048, 0.052, min_end_wheel));
        let hub = 1.0 - smoothstep(0.012, 0.018, min_end_wheel);
        let spoke_band = smoothstep(0.015, 0.020, min_end_wheel) * (1.0 - smoothstep(0.038, 0.044, min_end_wheel));
        let w_shade = 0.48 + 0.58 * spoke * spoke_band + 0.50 * ring + 0.55 * hub;
        return base_col * w_shade;
    }

    // Due rulli intermedi di supporto con rotazione sincronizzata
    let min_mid_wheel = min(dist_m1, dist_m2);
    if (min_mid_wheel < 0.042) {
        let dz_m = select(z - 0.075, z - (-0.115), dist_m1 <= dist_m2);
        let ang = atan2(dy, dz_m) - tread_phase * tau;
        let spoke = 0.5 + 0.5 * cos(3.0 * ang);
        let hub = 1.0 - smoothstep(0.010, 0.015, min_mid_wheel);
        let spoke_band = smoothstep(0.013, 0.018, min_mid_wheel) * (1.0 - smoothstep(0.034, 0.040, min_mid_wheel));
        let w_shade = 0.46 + 0.48 * spoke * spoke_band + 0.45 * hub;
        return base_col * w_shade;
    }

    // Telaio interno scuro tra i rulli
    return base_col * 0.55;
}

// Espressioni facciali animate per Galatto (occhio SX, occhio DX e bocca indipendenti).
// Codifica `face_code = expr_id * 2.0 + intensity`:
// 1 = Blink, 2 = Occhiolino SX, 3 = Occhiolino DX, 4 = Concentrato (in mira),
// 5 = Sorpreso ("O"), 6 = Felice (^ ^), 7 = Neutra seriosa ma non troppo.
fn apply_galatto_face(
    raw_albedo: vec3<f32>,
    local_pos: vec3<f32>,
    uv: vec2<f32>,
    face_code: f32,
) -> vec3<f32> {
    if (face_code <= 0.001) {
        return raw_albedo;
    }
    let expr_id = i32(floor(face_code * 0.5 + 0.0001));
    let t = clamp(face_code - f32(expr_id) * 2.0, 0.0, 1.0);
    if (expr_id <= 0 || t <= 0.001) {
        return raw_albedo;
    }

    let plate_col = vec3<f32>(0.78, 0.81, 0.85);
    let lid_col = vec3<f32>(0.68, 0.72, 0.77);
    let dark_col = vec3<f32>(0.11, 0.14, 0.19);
    let white_col = vec3<f32>(0.95, 0.97, 0.99);
    let iris_col = vec3<f32>(0.15, 0.45, 0.78);

    // 1) OCCHI: u in [0.51, 0.99], v in [0.01, 0.25]; local_pos.x < 0 = occhio SX, > 0 = occhio DX
    if (uv.x > 0.51 && uv.y > 0.01 && uv.y < 0.25) {
        let is_left_eye = local_pos.x < 0.0;
        let ex = (uv.x - 0.75) / 0.23; // -1 = lato naso, +1 = lato esterno
        let ey = (uv.y - 0.13) / 0.11; // -1 = alto, +1 = basso
        let oval_r = length(vec2<f32>(ex * 0.92, ey * 0.96));
        let inside_oval = 1.0 - smoothstep(0.84, 0.92, oval_r);

        if (expr_id == 1) {
            // Blink naturale: palpebra che scende dall'alto su entrambi gli occhi
            let lid_y = mix(-0.98, 0.88, t);
            let under_lid = 1.0 - smoothstep(lid_y - 0.08, lid_y + 0.04, ey);
            let lash = smoothstep(lid_y - 0.12, lid_y - 0.04, ey)
                * (1.0 - smoothstep(lid_y - 0.02, lid_y + 0.06, ey));
            var col = mix(raw_albedo, lid_col, under_lid * inside_oval);
            col = mix(col, dark_col, lash * inside_oval);
            return col;
        }

        let wink_this_eye = (expr_id == 2 && is_left_eye)
            || (expr_id == 3 && !is_left_eye)
            || (expr_id == 6);
        if (wink_this_eye) {
            // Occhiolino di complicità o occhio felice (^): arco sorridente pulito sulla placca
            let arc_y = 0.08 + 0.42 * ex * ex;
            let arc_dist = abs(ey - arc_y);
            let arc_mask = (1.0 - smoothstep(0.10, 0.17, arc_dist))
                * (1.0 - smoothstep(0.68, 0.78, abs(ex)));
            let target_col = mix(plate_col, dark_col, arc_mask);
            return mix(raw_albedo, target_col, t * (1.0 - smoothstep(0.92, 0.99, oval_r)));
        }

        if (expr_id == 4) {
            // Concentrato / in mira: sopracciglio inclinato verso il centro + leggero restringimento
            let brow_y = -0.22 - 0.32 * ex;
            let upper_lid = 1.0 - smoothstep(brow_y - 0.07, brow_y + 0.03, ey);
            let brow_line = smoothstep(brow_y - 0.12, brow_y - 0.04, ey)
                * (1.0 - smoothstep(brow_y - 0.01, brow_y + 0.07, ey));
            var col = mix(raw_albedo, lid_col, upper_lid * inside_oval * t);
            col = mix(col, dark_col, brow_line * inside_oval * t);
            return col;
        }

        if (expr_id == 5) {
            // Sorpreso: occhio spalancato con pupilla più piccola e centrata
            let pupil_r = length(vec2<f32>(ex * 0.88, ey * 0.95));
            let rim = smoothstep(0.80, 0.87, oval_r) * (1.0 - smoothstep(0.92, 0.97, oval_r));
            let iris = 1.0 - smoothstep(0.32, 0.38, pupil_r);
            let pupil = 1.0 - smoothstep(0.16, 0.21, pupil_r);
            let spec = 1.0 - smoothstep(0.06, 0.10, length(vec2<f32>(ex + 0.10, ey + 0.10)));
            var surp = mix(plate_col, white_col, inside_oval);
            surp = mix(surp, iris_col, iris);
            surp = mix(surp, dark_col, pupil);
            surp = mix(surp, white_col, spec);
            surp = mix(surp, dark_col, rim);
            return mix(raw_albedo, surp, t);
        }

        if (expr_id == 7) {
            // Neutra seriosa ma non troppo: palpebra superiore orizzontale leggermente abbassata, sguardo calmo
            let lid_y = -0.44;
            let upper_lid = 1.0 - smoothstep(lid_y - 0.06, lid_y + 0.04, ey);
            let lid_edge = smoothstep(lid_y - 0.10, lid_y - 0.03, ey)
                * (1.0 - smoothstep(lid_y - 0.01, lid_y + 0.06, ey));
            var col = mix(raw_albedo, lid_col, upper_lid * inside_oval * t);
            col = mix(col, dark_col, lid_edge * inside_oval * t);
            return col;
        }
    }

    // 2) BOCCA / SORRISO: u in [0.51, 0.99], v in [0.25, 0.49]
    if (uv.x > 0.51 && uv.y > 0.25 && uv.y < 0.49) {
        let mx = (uv.x - 0.75) / 0.23;
        let my = (uv.y - 0.37) / 0.11;
        // Ridisegna solo dentro il riquadro interno della bocca, preservando rivetti e mento blu
        let inner_box = (1.0 - smoothstep(0.68, 0.75, abs(mx)))
            * smoothstep(-0.66, -0.58, my)
            * (1.0 - smoothstep(0.42, 0.50, my));
        if (inner_box <= 0.001) {
            return raw_albedo;
        }

        if (expr_id == 2 || expr_id == 3 || expr_id == 6) {
            // Sorriso ampio e raggiante (occhiolino o felice)
            let upper_curve = -0.32 + 0.24 * mx * mx;
            let lower_curve = 0.34 - 0.56 * mx * mx;
            let in_mouth = smoothstep(upper_curve - 0.04, upper_curve + 0.03, my)
                * (1.0 - smoothstep(lower_curve - 0.03, lower_curve + 0.04, my))
                * (1.0 - smoothstep(0.60, 0.67, abs(mx)));
            let teeth = in_mouth * (1.0 - smoothstep(upper_curve + 0.12, upper_curve + 0.19, my));
            var m_col = mix(plate_col, dark_col, in_mouth);
            m_col = mix(m_col, white_col, teeth);
            return mix(raw_albedo, m_col, t * inner_box);
        }

        if (expr_id == 4) {
            // Concentrato / serio: linea orizzontale decisa da robot in mira
            let bar = (1.0 - smoothstep(0.08, 0.13, abs(my + 0.04)))
                * (1.0 - smoothstep(0.44, 0.50, abs(mx)));
            let m_col = mix(plate_col, dark_col, bar);
            return mix(raw_albedo, m_col, t * inner_box);
        }

        if (expr_id == 5) {
            // Sorpreso: bocca a "O"
            let o_r = length(vec2<f32>(mx / 0.28, (my + 0.06) / 0.38));
            let o_fill = 1.0 - smoothstep(0.84, 0.96, o_r);
            let o_inner = 1.0 - smoothstep(0.62, 0.74, o_r);
            var m_col = mix(plate_col, dark_col, o_fill);
            m_col = mix(m_col, vec3<f32>(0.05, 0.07, 0.10), o_inner);
            return mix(raw_albedo, m_col, t * inner_box);
        }

        if (expr_id == 7) {
            // Neutra seriosa ma non troppo: linea composta con un accenno di sorriso agli angoli
            let curve_y = 0.02 - 0.22 * mx * mx;
            let line = (1.0 - smoothstep(0.06, 0.11, abs(my - curve_y)))
                * (1.0 - smoothstep(0.46, 0.54, abs(mx)));
            let m_col = mix(plate_col, dark_col, line);
            return mix(raw_albedo, m_col, t * inner_box);
        }
    }

    return raw_albedo;
}

@fragment
fn fs_textured_mesh(in: TexturedMeshVertexOutput) -> @location(0) vec4<f32> {
    let tex_col = textureSample(albedo_tex, albedo_sampler, in.uv);
    let base_raw_albedo = tex_col.rgb * in.color.rgb;
    let tread_albedo = apply_galatto_treads(base_raw_albedo, in.local_pos, in.uv, in.tread_phase);
    let raw_albedo = apply_galatto_face(tread_albedo, in.local_pos, in.uv, in.face_code);
    let sc = apply_scorch(raw_albedo, in.local_pos, in.scorch);
    let albedo = sc.albedo;
    let alpha = tex_col.a * in.color.a;

    let key_dir = normalize(vec3<f32>(-0.65, 0.85, 0.45));
    let fill_dir = normalize(vec3<f32>(0.70, 0.25, -0.55));
    let n = normalize(in.world_normal);
    let to_cam = camera.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let view_dir = to_cam / max(dist, 0.001);
    let half_vec = normalize(key_dir + view_dir);

    let key = max(dot(n, key_dir), 0.0);
    let fill = max(dot(n, fill_dir), 0.0);
    let spec = pow(max(dot(n, half_vec), 0.0), 28.0) * 0.24 * sc.spec_mul;
    let rim = pow(1.0 - max(dot(n, view_dir), 0.0), 3.0) * 0.14;
    let rim_col = mix(
        vec3<f32>(0.45, 0.68, 0.88),
        vec3<f32>(0.58, 0.30, 0.14),
        in.scorch * 0.78,
    );

    if (camera.camera_pos.w > 0.5) {
        let depth_t = clamp((dist - 14.0) / 96.0, 0.0, 1.0);
        let near_k = pow(1.0 - depth_t, 1.4);
        let fog_col = vec3<f32>(0.045, 0.095, 0.135);

        var base_shade = 0.42 + 0.52 * key + 0.18 * fill;
        if (in.fixed_color > 2.5) {
            base_shade = 0.62 + 0.50 * key + 0.18 * fill;
        } else if (in.fixed_color > 1.5) {
            base_shade = 0.52 + 0.50 * key + 0.18 * fill;
        }
        let depth_lum = 0.42 + 0.96 * near_k;
        let deep_space_t = clamp((dist - 105.0) / 160.0, 0.0, 1.0);
        let eff_lum = mix(depth_lum, 0.88, deep_space_t);
        let lit_rgb = albedo * (base_shade * eff_lum)
            + vec3<f32>(1.0, 0.97, 0.92) * (spec * (0.35 + 0.85 * near_k))
            + rim_col * (rim * (0.35 + 0.65 * near_k))
            + sc.ember;
        let fog_strength = select(0.42, 0.22, in.fixed_color > 1.5) * (1.0 - deep_space_t * 0.82);
        return vec4<f32>(mix(lit_rgb, fog_col, depth_t * fog_strength), alpha);
    }

    var base_shade = 0.44 + 0.52 * key + 0.18 * fill;
    if (in.fixed_color > 2.5) {
        base_shade = 0.64 + 0.48 * key + 0.16 * fill;
    } else if (in.fixed_color > 1.5) {
        base_shade = 0.54 + 0.50 * key + 0.18 * fill;
    }
    let lit_rgb = albedo * base_shade
        + vec3<f32>(1.0, 0.97, 0.92) * spec
        + rim_col * rim
        + sc.ember;
    return vec4<f32>(lit_rgb, alpha);
}

// --- Pipeline 6: Sfera universo (spazio profondo + tenue fascia galattica procedurale) ---
@fragment
fn fs_unlit_sky(in: MeshVertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.local_pos);
    let seed = camera.sky_params.z;
    // Piano galattico inclinato rispetto all'orizzonte (varia con il seme del cielo)
    let tilt_a = 0.68 + fract(seed * 0.173) * 0.55;
    let rot_a = fract(seed * 0.317) * 6.283185;
    let gp_normal = normalize(vec3<f32>(
        sin(tilt_a) * cos(rot_a),
        cos(tilt_a),
        sin(tilt_a) * sin(rot_a),
    ));
    let band_dist = abs(dot(dir, gp_normal));
    let band = exp(-band_dist * band_dist * 11.0);

    // Tenue velatura granulare stile Via Lattea (molto scura per preservare il contrasto coi bersagli)
    let p = dir * 3.8 + vec3<f32>(seed * 0.37, -seed * 0.23, seed * 0.19);
    let g1 = 0.5 + 0.5 * dot(sin(p), cos(p.yzx)) * 0.55;
    let g2 = 0.5 + 0.5 * dot(sin(p * 2.15 + 1.7), cos(p.zxy * 2.05 - 0.9)) * 0.55;
    let dust = clamp(g1 * 0.62 + g2 * 0.38, 0.0, 1.0);
    let mw_col = mix(
        vec3<f32>(0.008, 0.011, 0.024),
        vec3<f32>(0.022, 0.020, 0.038),
        dust,
    );
    let bg = in.color.rgb + mw_col * (band * (0.45 + 0.85 * dust));
    return vec4<f32>(bg, 1.0);
}

// --- Pipeline 6b: Oggetti del cielo profondo (galassie a spirale/ellittiche e nebulose) ---
struct DeepSkyInstanceInput {
    @location(1) pos_and_size: vec4<f32>,
    @location(2) color_core: vec4<f32>,
    @location(3) color_outer_and_kind: vec4<f32>,
    @location(4) params: vec4<f32>,
};

struct DeepSkyVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) quad_uv: vec2<f32>,
    @location(1) color_core: vec4<f32>,
    @location(2) color_outer_and_kind: vec4<f32>,
    @location(3) params: vec4<f32>,
};

fn sky_fbm2(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var acc = 0.0;
    var amp = 0.52;
    for (var i = 0; i < 4; i = i + 1) {
        acc = acc + amp * ground_noise2(p);
        p = vec2<f32>(p.x * 1.62 - p.y * 1.18, p.x * 1.18 + p.y * 1.62) + vec2<f32>(7.3, 13.7);
        amp = amp * 0.5;
    }
    return acc;
}

@vertex
fn vs_deepsky(v: StarVertexInput, inst: DeepSkyInstanceInput) -> DeepSkyVertexOutput {
    let obj_pos = inst.pos_and_size.xyz;
    let ang_size = inst.pos_and_size.w;
    let to_cam = camera.camera_pos.xyz - obj_pos;
    let dist = max(length(to_cam), 0.1);
    let fwd = to_cam / dist;

    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(fwd.y) > 0.95) {
        up_ref = vec3<f32>(0.0, 0.0, 1.0);
    }
    let right = normalize(cross(up_ref, fwd));
    let up = cross(fwd, right);

    let half_w = dist * ang_size;
    let world_pos = obj_pos + (right * v.quad_uv.x + up * v.quad_uv.y) * half_w;

    var out: DeepSkyVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.quad_uv = v.quad_uv;
    out.color_core = inst.color_core;
    out.color_outer_and_kind = inst.color_outer_and_kind;
    out.params = inst.params;
    return out;
}

@fragment
fn fs_deepsky(in: DeepSkyVertexOutput) -> @location(0) vec4<f32> {
    let roll = in.params.x;
    let aspect = max(in.params.y, 0.25);
    let seed = in.params.z;
    let kind = in.color_outer_and_kind.w;
    let opacity = in.color_core.a;
    let col_core = in.color_core.rgb;
    let col_outer = in.color_outer_and_kind.rgb;

    let ca = cos(roll);
    let sa = sin(roll);
    let rot_uv = vec2<f32>(
        in.quad_uv.x * ca - in.quad_uv.y * sa,
        in.quad_uv.x * sa + in.quad_uv.y * ca,
    );
    let p = vec2<f32>(rot_uv.x, rot_uv.y / aspect);
    let r = length(p);
    if (r > 1.0) {
        discard;
    }

    if (kind < 0.5) {
        // Galassia a spirale inclinata: nucleo caldo + bracci logaritmici con addensamenti stellari
        let theta = atan2(p.y, p.x);
        let core = exp(-r * r * 28.0) * 1.15 + exp(-r * 6.8) * 0.36;
        let disk = exp(-r * 3.0) * smoothstep(1.0, 0.20, r);
        let arm_phase = 2.0 * theta - seed * log(max(r, 0.045));
        let arms = pow(0.5 + 0.5 * cos(arm_phase), 2.35);
        let sub_arms = pow(0.5 + 0.5 * cos(arm_phase * 2.0 + 1.35), 3.0) * 0.26;
        let clump = 0.70 + 0.30 * sky_fbm2(p * 6.5 + vec2<f32>(seed, -seed));
        let spiral = (arms + sub_arms) * clump * smoothstep(0.05, 0.24, r) * smoothstep(1.0, 0.16, r);

        let edge_fade = smoothstep(1.0, 0.62, r);
        let core_w = clamp(core * 1.15, 0.0, 1.0);
        let rgb = mix(col_outer, col_core, core_w) * (disk * 0.34 + spiral * 0.95) + col_core * (core * 0.92);
        let alpha = clamp((core * 0.92 + disk * 0.34 + spiral * 0.72) * opacity * edge_fade, 0.0, 0.95);
        if (alpha < 0.004) {
            discard;
        }
        return vec4<f32>(rgb, alpha);
    }

    if (kind < 1.5) {
        // Galassia ellittica / lenticolare
        let core = exp(-r * r * 24.0);
        let halo = exp(-r * 3.6) * smoothstep(1.0, 0.12, r);
        let edge_fade = smoothstep(1.0, 0.56, r);
        let rgb = mix(col_outer, col_core, clamp(core * 1.25 + 0.18, 0.0, 1.0)) * (halo * 0.80 + core * 1.10);
        let alpha = clamp((core * 0.90 + halo * 0.62) * opacity * edge_fade, 0.0, 0.90);
        if (alpha < 0.004) {
            discard;
        }
        return vec4<f32>(rgb, alpha);
    }

    // Nebulosa morbida con filamenti e domain-warping
    let s_off = vec2<f32>(seed * 0.71, -seed * 0.43);
    let warp = vec2<f32>(
        sky_fbm2(p * 2.3 + s_off),
        sky_fbm2(p * 2.3 - s_off.yx + vec2<f32>(4.1, 2.7)),
    ) - vec2<f32>(0.5, 0.5);
    let q = p + warp * 0.42;
    let cloud = sky_fbm2(q * 2.9 + s_off * 0.6);
    let fil = smoothstep(0.28, 0.86, cloud);
    let envelope = smoothstep(1.0, 0.14, r) * smoothstep(1.0, 0.38, r);
    let core_glow = smoothstep(0.75, 0.05, r) * smoothstep(0.32, 0.82, cloud);
    let rgb = mix(col_outer, col_core, clamp(core_glow * 1.15, 0.0, 1.0)) * (0.72 + 0.65 * core_glow);
    let alpha = clamp(fil * envelope * opacity * 1.55, 0.0, 0.58);
    if (alpha < 0.004) {
        discard;
    }
    return vec4<f32>(rgb, alpha);
}

// --- Pipeline 7: Stelle (pallini + stelline a 4 punte, con baluginio opzionale su GPU) ---
struct StarVertexInput {
    @location(0) quad_uv: vec2<f32>,
};

struct StarInstanceInput {
    @location(1) pos_and_size: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) style: vec4<f32>,
};

struct StarVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) quad_uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) style_twinkle: vec4<f32>,
};

@vertex
fn vs_star(v: StarVertexInput, inst: StarInstanceInput) -> StarVertexOutput {
    let star_pos = inst.pos_and_size.xyz;
    let ang_size = inst.pos_and_size.w;
    let is_star_shape = inst.style.x;
    let to_cam = camera.camera_pos.xyz - star_pos;
    let dist = max(length(to_cam), 0.1);
    let fwd = to_cam / dist;

    var up_ref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(fwd.y) > 0.95) {
        up_ref = vec3<f32>(0.0, 0.0, 1.0);
    }
    let right = normalize(cross(up_ref, fwd));
    let up = cross(fwd, right);

    var twinkle = 1.0;
    var size_mod = 1.0;
    if (camera.sky_params.y > 0.5) {
        let phase = camera.sky_params.x * inst.style.z + inst.style.y;
        // Doppia armonica morbida per un baluginio naturale e non meccanico
        let wave = 0.65 * sin(phase) + 0.35 * sin(phase * 1.73 + 1.1);
        let lum_depth = select(0.28, 0.42, is_star_shape > 0.5);
        twinkle = 1.0 + wave * lum_depth;
        size_mod = 1.0 + wave * select(0.10, 0.20, is_star_shape > 0.5);
    }

    // Le stelline a 4 punte usano un quad leggermente più ampio per far sfumare i 4 raggi sottili
    let shape_scale = select(1.0, 2.2, is_star_shape > 0.5);
    let half_w = dist * ang_size * shape_scale * size_mod;
    let world_pos = star_pos + (right * v.quad_uv.x + up * v.quad_uv.y) * half_w;

    var out: StarVertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.quad_uv = v.quad_uv;
    out.color = inst.color;
    out.style_twinkle = vec4<f32>(is_star_shape, twinkle, inst.style.w, 0.0);
    return out;
}

@fragment
fn fs_star(in: StarVertexOutput) -> @location(0) vec4<f32> {
    let is_star_shape = in.style_twinkle.x;
    let twinkle = in.style_twinkle.y;

    if (is_star_shape > 0.5) {
        let angle = in.style_twinkle.z;
        let ca = cos(angle);
        let sa = sin(angle);
        let p = vec2<f32>(
            in.quad_uv.x * ca - in.quad_uv.y * sa,
            in.quad_uv.x * sa + in.quad_uv.y * ca,
        );
        let d = length(p);
        if (d > 1.0) {
            discard;
        }
        let core = smoothstep(0.42, 0.05, d);
        let ax = abs(p.x);
        let ay = abs(p.y);
        let spike_h = exp(-ay * 14.0) * smoothstep(1.0, 0.08, ax);
        let spike_v = exp(-ax * 14.0) * smoothstep(1.0, 0.08, ay);
        let shape_a = clamp(core + (spike_h + spike_v) * 0.72, 0.0, 1.0);
        if (shape_a < 0.02) {
            discard;
        }
        let hot = smoothstep(0.28, 0.0, d);
        let rgb = mix(in.color.rgb, vec3<f32>(1.0, 1.0, 1.0), hot * 0.45) * twinkle;
        return vec4<f32>(rgb, clamp(shape_a * in.color.a * twinkle, 0.0, 1.0));
    }

    let d = length(in.quad_uv);
    if (d > 1.0) {
        discard;
    }
    let core = smoothstep(1.0, 0.18, d);
    let hot = smoothstep(0.50, 0.0, d);
    let rgb = mix(in.color.rgb, vec3<f32>(1.0, 1.0, 1.0), hot * 0.25) * twinkle;
    return vec4<f32>(rgb, clamp(core * in.color.a * twinkle, 0.0, 1.0));
}

// --- Maschera circolare depth-only per il cannocchiale PiP 1ª persona ---
struct ScopeMaskOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_scope_mask(@builtin(vertex_index) vid: u32) -> ScopeMaskOut {
    let x = f32((vid & 1u) << 2u) - 1.0;
    let y = f32((vid & 2u) << 1u) - 1.0;
    var out: ScopeMaskOut;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

@fragment
fn fs_scope_mask(in: ScopeMaskOut) -> @location(0) vec4<f32> {
    if (dot(in.uv, in.uv) <= 1.0) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}
