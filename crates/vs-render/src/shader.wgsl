// Studio lighting: shadowed key light, fill and rim lights, sky/ground
// ambient, GGX specular, procedural grime by material wear, ACES tone map.

struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xyz: direction toward the key light.
    key_dir: vec4<f32>,
    // x: 1 if the target is non-sRGB (encode gamma here). y: exposure.
    // z: ground radius. w: machine scale (for grime frequency and height).
    options: vec4<f32>,
};

struct Object {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    // x: roughness, y: metallic, z: 1 for the ground disc, w: wear.
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> object: Object;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;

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

@vertex
fn vs_shadow(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>) -> @builtin(position) vec4<f32> {
    return globals.light_view_proj * object.model * vec4<f32>(pos, 1.0);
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

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.3183099 + vec3<f32>(0.1, 0.2, 0.3)) * 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
            mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y),
        mix(mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
            mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y),
        u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.7) * 0.3 + noise(p * 7.1) * 0.15;
}

// 3x3 PCF lookup into the key light's shadow map: 1 = lit, 0 = shadowed.
fn shadow(world_pos: vec3<f32>, n: vec3<f32>) -> f32 {
    let biased = world_pos + n * 0.02 * globals.options.w;
    let lp = globals.light_view_proj * vec4<f32>(biased, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(f32(x), f32(y)) * texel * 1.5, ndc.z - 0.0015);
        }
    }
    let inside = uv.x > 0.0 && uv.x < 1.0 && uv.y > 0.0 && uv.y < 1.0 && ndc.z < 1.0;
    return select(1.0, sum / 9.0, inside);
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let v = normalize(globals.camera_pos.xyz - in.world_pos);
    let key = normalize(globals.key_dir.xyz);
    let scale = globals.options.w;

    if (object.params.z > 1.5) {
        // Pin marker: flat bright colour with a simple rim so it reads as a ball.
        let rim = 0.6 + 0.4 * max(dot(normalize(in.normal), v), 0.0);
        return vec4<f32>(encode(object.base_color.rgb * rim), 1.0);
    }

    if (object.params.z > 0.5) {
        // Ground: concrete-like floor with the machine's real shadow, fading out.
        let r = length(in.world_pos.xy) / globals.options.z;
        let fade = smoothstep(1.0, 0.3, r);
        let lit = shadow(in.world_pos, vec3<f32>(0.0, 0.0, 1.0));
        let grain = 0.85 + 0.15 * fbm(in.world_pos * 3.0);
        let floor_col = object.base_color.rgb * grain * (0.35 + 0.65 * lit);
        return vec4<f32>(encode(aces(floor_col * globals.options.y * 1.4)), fade);
    }

    var n = normalize(in.normal);
    if (!front) { n = -n; }
    var base = object.base_color.rgb;
    var rough = clamp(object.params.x, 0.04, 1.0);
    var metal = object.params.y;

    // Grime: a fine dusting everywhere, heavier low down and on upward faces,
    // broken up by noise so panels don't read as plastic.
    let wear = object.params.w;
    if (wear > 0.0) {
        let height = 1.0 - smoothstep(0.0, 1.6 * scale, in.world_pos.z);
        let p = in.world_pos * (10.0 / scale);
        let patches = fbm(p) * 0.7 + fbm(p * 3.3) * 0.3;
        let dust = smoothstep(0.25, 0.95, patches * (0.5 + 0.6 * height) + max(n.z, 0.0) * 0.2 + height * 0.15);
        let amount = clamp(wear * (0.18 + 0.5 * dust), 0.0, 0.6);
        base = mix(base, vec3<f32>(0.17, 0.14, 0.11), amount);
        rough = mix(rough, 0.92, amount);
        metal = metal * (1.0 - amount * 0.8);
        base *= 0.95 + 0.05 * noise(in.world_pos * (60.0 / scale));
    }

    let f0 = mix(vec3<f32>(0.04), base, metal);
    let diffuse = base * (1.0 - metal);

    let lit = shadow(in.world_pos, n);
    var color = (diffuse / PI + ggx(n, v, key, rough, f0)) * max(dot(n, key), 0.0) * 3.4 * lit;
    // Fill (front-right, low) and rim (behind), unshadowed.
    let fill = normalize(vec3<f32>(0.5, -0.8, 0.35));
    let rim = normalize(vec3<f32>(-0.8, 0.1, 0.6));
    color += (diffuse / PI + ggx(n, v, fill, rough, f0)) * max(dot(n, fill), 0.0) * 0.9;
    color += (diffuse / PI + ggx(n, v, rim, rough, f0)) * max(dot(n, rim), 0.0) * 1.3;
    // Sky/ground ambient with a cheap occlusion term toward the ground.
    let sky = mix(vec3<f32>(0.16, 0.15, 0.14), vec3<f32>(0.4, 0.44, 0.5), n.z * 0.5 + 0.5);
    let ao = mix(0.45, 1.0, clamp(in.world_pos.z / (0.9 * scale) + 0.15, 0.0, 1.0));
    // Reflected sky for metals and glass.
    let r = reflect(-v, n);
    let env = mix(vec3<f32>(0.18, 0.17, 0.16), vec3<f32>(0.55, 0.62, 0.72), smoothstep(-0.2, 0.6, r.z));
    let fres = f0 + (1.0 - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    color += diffuse * sky * ao + env * fres * (1.0 - rough) * ao;

    // Glass: let the interior show through, but keep reflections strong.
    let alpha = clamp(object.base_color.a + (1.0 - object.base_color.a) * fres.x * 2.0, 0.0, 1.0);
    return vec4<f32>(encode(aces(color * globals.options.y)), alpha);
}
