// Studio lighting: key, fill and rim lights plus a sky/ground ambient term,
// GGX specular, ACES tone mapping. Matches the catalog-photo look.

struct Globals {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // x: 1 if the target is non-sRGB and we must encode gamma ourselves.
    // y: exposure. z: ground radius.
    options: vec4<f32>,
};

struct Object {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    // x: roughness, y: metallic, z: 1 for the ground disc.
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> object: Object;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>) -> VsOut {
    let world = object.model * vec4<f32>(pos, 1.0);
    var out: VsOut;
    out.clip = globals.view_proj * world;
    out.world_pos = world.xyz;
    out.normal = (object.model * vec4<f32>(normal, 0.0)).xyz;
    return out;
}

const PI: f32 = 3.14159265;

fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l);
    let nh = max(dot(n, h), 0.0);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let a = rough * rough;
    let a2 = a * a;
    let d = a2 / (PI * pow(nh * nh * (a2 - 1.0) + 1.0, 2.0));
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let g = (nl / (nl * (1.0 - k) + k)) * (nv / (nv * (1.0 - k) + k));
    let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(h, v), 0.0), 5.0);
    return d * g * f / max(4.0 * nl * nv, 1e-3);
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn encode(c: vec3<f32>) -> vec3<f32> {
    if (globals.options.x > 0.5) {
        return pow(c, vec3<f32>(1.0 / 2.2));
    }
    return c;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let v = normalize(globals.camera_pos.xyz - in.world_pos);

    if (object.params.z > 0.5) {
        // Ground: soft studio floor fading out, with a contact shadow under the machine.
        let r = length(in.world_pos.xy) / globals.options.z;
        let fade = smoothstep(1.0, 0.25, r);
        let shadow = 1.0 - 0.55 * smoothstep(0.55, 0.0, length(in.world_pos.xy / vec2<f32>(3.2, 2.0)) * 0.6);
        let floor_col = object.base_color.rgb * shadow;
        return vec4<f32>(encode(aces(floor_col * globals.options.y)), fade);
    }

    var n = normalize(in.normal);
    if (!front) { n = -n; }
    let base = object.base_color.rgb;
    let rough = clamp(object.params.x, 0.04, 1.0);
    let metal = object.params.y;
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let diffuse = base * (1.0 - metal);

    // Key (front-left, high), fill (front-right, low), rim (behind).
    let lights = array<vec4<f32>, 3>(
        vec4<f32>(normalize(vec3<f32>(0.6, 0.7, 0.9)), 3.2),
        vec4<f32>(normalize(vec3<f32>(0.5, -0.8, 0.35)), 1.1),
        vec4<f32>(normalize(vec3<f32>(-0.8, 0.1, 0.6)), 1.6),
    );
    var color = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let l = lights[i].xyz;
        let nl = max(dot(n, l), 0.0);
        color += (diffuse / PI + ggx(n, v, l, rough, f0)) * nl * lights[i].w;
    }
    // Hemisphere ambient: bright sky, darker floor bounce.
    let sky = mix(vec3<f32>(0.18, 0.17, 0.16), vec3<f32>(0.42, 0.45, 0.5), n.z * 0.5 + 0.5);
    let ao = mix(0.55, 1.0, clamp(in.world_pos.z * 0.8 + 0.3, 0.0, 1.0));
    color += (diffuse + f0 * (1.0 - rough) * 0.6) * sky * ao;

    return vec4<f32>(encode(aces(color * globals.options.y)), 1.0);
}
