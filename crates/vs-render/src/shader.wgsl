// Studio lighting: shadowed key light, fill and rim lights, sky/ground
// ambient, GGX specular, procedural grime by material wear, ACES tone map.

struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    // xyz: direction toward the key light. w: 0 studio, 1 low sun.
    key_dir: vec4<f32>,
    // x: 1 if the target is non-sRGB (encode gamma here). y: exposure.
    // z: ground radius. w: machine scale (for grime frequency and height).
    options: vec4<f32>,
};

struct Object {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    // x: roughness, y: metallic, z: 1 ground / 2 marker, w: wear susceptibility.
    params: vec4<f32>,
    // x: machine condition (0 new .. 1 derelict), y: finish (0 paint,
    // 1 bare steel, 2 glass, 3 rubber, 4 chrome), z: 1 once textured.
    extra: vec4<f32>,
    // Weathering layer strengths from the texture step: chips, rust, dust, mud.
    layers: vec4<f32>,
    // x: sun fade, y: streaks and scratches.
    layers2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> object: Object;
@group(2) @binding(0) var shadow_map: texture_depth_2d;
@group(2) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(0) var t_albedo: texture_2d<f32>;
@group(3) @binding(1) var t_normal: texture_2d<f32>;
@group(3) @binding(2) var t_orm: texture_2d<f32>;
@group(3) @binding(3) var t_samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>) -> VsOut {
    let world = object.model * vec4<f32>(pos, 1.0);
    var out: VsOut;
    out.uv = uv;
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

/// Tangent frame from screen-space derivatives (no stored tangents needed).
fn cotangent_frame(n: vec3<f32>, p: vec3<f32>, uv: vec2<f32>) -> mat3x3<f32> {
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let invmax = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
    return mat3x3<f32>(t * invmax, b * invmax, n);
}

/// What a reflected ray sees: the floor (with the machine's shadow) below
/// the horizon, sky above. Gives mirrors, chrome and glass real content.
fn environment(p: vec3<f32>, r: vec3<f32>) -> vec3<f32> {
    let sun = globals.key_dir.w;
    var sky = mix(vec3<f32>(0.2, 0.19, 0.18), vec3<f32>(0.55, 0.62, 0.72), smoothstep(-0.05, 0.6, r.z));
    var horizon = vec3<f32>(0.42, 0.42, 0.42);
    if (sun > 0.5) {
        // Evening: deep blue overhead, a warm band at the horizon and the
        // sun's own glow, so paint shows a real highlight.
        let toward = max(dot(normalize(r), normalize(globals.key_dir.xyz)), 0.0);
        sky = mix(vec3<f32>(0.75, 0.6, 0.45), vec3<f32>(0.28, 0.42, 0.7), smoothstep(0.0, 0.5, r.z));
        sky += vec3<f32>(6.0, 4.4, 2.6) * pow(toward, 180.0) + vec3<f32>(0.9, 0.6, 0.3) * pow(toward, 12.0);
        horizon = vec3<f32>(0.7, 0.58, 0.46);
    }
    let above = mix(horizon, sky, smoothstep(0.0, 0.25, r.z));
    if (r.z > 0.08) {
        return above;
    }
    // Floor and sky run into each other: a studio has no hard horizon, and
    // one would draw a line straight across every flat glossy panel.
    let down = min(r.z, -0.01);
    let q = p + r * (-p.z / down);
    let fade = smoothstep(1.0, 0.3, length(q.xy) / globals.options.z);
    // Paint isn't a mirror: the machine's shadow on the floor shows in it
    // only as a soft darkening, never as a sharp outline.
    var lit = 0.0;
    let spread = 0.22 * globals.options.w + 0.12 * min(length(q - p), 4.0);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996;
        let o = vec2<f32>(cos(a), sin(a)) * sqrt((f32(i) + 0.5) / 12.0) * spread * 2.2;
        lit += shadow(q + vec3<f32>(o, 0.0), vec3<f32>(0.0, 0.0, 1.0));
    }
    lit = lit / 12.0;
    let floor_col = vec3<f32>(0.3, 0.3, 0.31) * 0.92 * (0.6 + 0.4 * lit) * 1.4;
    let below = mix(vec3<f32>(0.1, 0.1, 0.11), floor_col, fade);
    return mix(below, above, smoothstep(-0.3, 0.08, r.z));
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
    let smooth_n = n;
    var base = object.base_color.rgb;
    var rough = clamp(object.params.x, 0.04, 1.0);
    var metal = object.params.y;

    // Baked maps from the texture step (sampled unconditionally: uniform flow).
    let ta = textureSample(t_albedo, t_samp, in.uv);
    let tn = textureSample(t_normal, t_samp, in.uv).xyz * 2.0 - 1.0;
    let to = textureSample(t_orm, t_samp, in.uv);
    let tbn = cotangent_frame(n, in.world_pos, in.uv);
    let baked = object.extra.w > 0.5;
    var baked_ao = 1.0;
    let glow = 1.0;
    if (baked) {
        base = ta.rgb;
        rough = clamp(to.g, 0.04, 1.0);
        metal = to.b;
        baked_ao = to.r;
        n = normalize(tbn * vec3<f32>(tn.x, -tn.y, max(tn.z, 0.05)));
    }

    // Weathering. `wear` says how much this material collects; `cond` is
    // the machine's age and use. Everything is in world space, scaled to the
    // machine, so it holds up close and doesn't swim as parts move far.
    let wear = object.params.w;
    let cond = object.extra.x;
    let finish = object.extra.y;
    // Untextured models show clean factory finish: weathering is the
    // texture step's job.
    let amt = clamp(wear * (0.25 + 1.5 * cond), 0.0, 1.0) * object.extra.z * select(1.0, 0.0, baked);
    let lay = object.layers;
    let lay2 = object.layers2;
    if (amt > 0.001) {
        let sc = 1.0 / scale;
        let p = in.world_pos;
        let low = 1.0 - smoothstep(0.0, 1.5 * scale, p.z);
        let up = max(n.z, 0.0);
        let vertical = 1.0 - abs(n.z);
        // Curvature from screen-space derivatives: high on fillets and edges.
        let curv = length(fwidth(n)) / max(length(fwidth(p)), 1e-5) * scale;
        let edge = smoothstep(5.0, 28.0, curv);

        if (finish < 0.5) {
            // Paint chips: start on edges and spread as the machine ages.
            let chip_n = fbm(p * 22.0 * sc) * 0.75 + noise(p * 70.0 * sc) * 0.25;
            let threshold = 0.78 - edge * 0.38 - cond * 0.22;
            let chip = smoothstep(threshold, threshold + 0.05, chip_n) * clamp((edge + cond * 0.5) * lay.x, 0.0, 1.0);
            let bare = smoothstep(threshold + 0.06, threshold + 0.14, chip_n) * chip;
            base = mix(base, vec3<f32>(0.11, 0.105, 0.1), chip);      // dark primer
            base = mix(base, vec3<f32>(0.4, 0.39, 0.37), bare);       // bright steel
            metal = mix(metal, 0.85, bare);
            rough = mix(rough, 0.4, bare);
            // Rust in old chips, bleeding a little downward.
            let rust_amt = clamp(smoothstep(0.45, 0.95, cond) * clamp(chip * 1.4, 0.0, 1.0) * (0.5 + 0.5 * fbm(p * 9.0 * sc)) * lay.y, 0.0, 1.0);
            base = mix(base, vec3<f32>(0.3, 0.12, 0.045), rust_amt);
            metal = metal * (1.0 - rust_amt);
            rough = mix(rough, 0.92, rust_amt);
            // Sun fade on surfaces facing up.
            let grey = dot(base, vec3<f32>(0.3, 0.59, 0.11));
            base = mix(base, vec3<f32>(grey) * 1.08 + 0.025, clamp(up * cond * 0.4 * lay2.x, 0.0, 0.9));
            // Fine scratches.
            let sp = p * 55.0 * sc;
            let warp = noise(sp * 0.08) * 6.0;
            let line = abs(fract(sp.x * 0.6 + sp.z * 0.4 + warp) - 0.5);
            let scratch = clamp(smoothstep(0.035, 0.0, line) * smoothstep(0.6, 0.85, noise(p * 5.0 * sc)) * amt * lay2.y, 0.0, 1.0);
            base = mix(base, vec3<f32>(0.3, 0.29, 0.27), scratch * 0.55);
        } else if (finish < 1.5) {
            // Bare steel: rust patches, polished where it rubs (low, facing down).
            let rust_amt = smoothstep(0.55, 0.85, fbm(p * 8.0 * sc)) * (0.25 + cond) * 0.8 * lay.y;
            base = mix(base, vec3<f32>(0.28, 0.12, 0.05), clamp(rust_amt, 0.0, 0.85));
            rough = mix(rough, 0.9, rust_amt);
            metal = metal * (1.0 - rust_amt * 0.8);
            let polish = smoothstep(0.3, 0.9, -n.z) * low;
            base = mix(base, vec3<f32>(0.5, 0.49, 0.47), polish * 0.6);
            metal = mix(metal, 0.9, polish * 0.6);
            rough = mix(rough, 0.3, polish * 0.6);
        }

        // Rain streaks running down vertical faces.
        let streak_n = noise(vec3<f32>(p.x * 34.0 * sc, p.y * 34.0 * sc, p.z * 2.5 * sc));
        let streak = clamp(smoothstep(0.58, 0.92, streak_n) * vertical * amt * lay2.y, 0.0, 1.0);
        base = base * (1.0 - streak * 0.4);
        // Dust settled on top surfaces.
        let dust_n = fbm(p * 6.0 * sc);
        let dust = clamp(smoothstep(0.25, 0.75, up * 0.7 + dust_n * 0.55) * up * amt * lay.z, 0.0, 0.85);
        base = mix(base, vec3<f32>(0.44, 0.39, 0.31), dust);
        rough = mix(rough, 0.95, dust);
        metal = metal * (1.0 - dust);
        // Mud and splash low down, heaviest at the tracks.
        let mud_n = fbm(p * vec3<f32>(10.0, 10.0, 4.0) * sc);
        let mud = clamp(smoothstep(0.4, 0.8, low * 1.15 + mud_n * 0.5 - 0.3) * (0.35 + 0.9 * cond) * wear * lay.w * object.extra.z * select(1.0, 0.0, baked), 0.0, 0.92);
        base = mix(base, vec3<f32>(0.16, 0.12, 0.08), mud);
        rough = mix(rough, 1.0, mud);
        metal = metal * (1.0 - mud);
        // Fine speckle so large panels never look like plastic.
        base = base * (0.95 + 0.05 * noise(p * 80.0 * sc));
    }

    let f0 = mix(vec3<f32>(0.04), base, metal);
    let diffuse = base * (1.0 - metal);
    let sun = globals.key_dir.w;
    // Paint carries a clear coat: a second, sharp reflection over the
    // colour, which is what makes it read as paint and not plastic.
    let coat = select(0.0, 1.0, finish < 0.5 && metal < 0.5) * (1.0 - smoothstep(0.25, 0.7, rough));
    let coat_f = 0.04 + 0.96 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    let coat_rough = 0.07;

    let key_col = mix(vec3<f32>(3.4), vec3<f32>(5.2, 3.9, 2.5), sun);
    let lit = shadow(in.world_pos, n) * mix(1.0, baked_ao, 0.5);
    let nk = max(dot(n, key), 0.0);
    var color = (diffuse / PI + ggx(n, v, key, rough, f0)) * nk * key_col * lit;
    color += ggx(n, v, key, coat_rough, vec3<f32>(0.04)) * nk * key_col * lit * coat;
    // Fill (front-right, low) and rim (behind), unshadowed.
    let fill = normalize(vec3<f32>(0.5, -0.8, 0.35));
    let rim = normalize(vec3<f32>(-0.8, 0.1, 0.6));
    let fill_k = mix(0.9, 0.25, sun);
    let rim_k = mix(1.3, 0.35, sun);
    color += (diffuse / PI + ggx(n, v, fill, rough, f0)) * max(dot(n, fill), 0.0) * fill_k;
    color += (diffuse / PI + ggx(n, v, rim, rough, f0)) * max(dot(n, rim), 0.0) * rim_k;
    // Sky/ground ambient with a cheap occlusion term toward the ground.
    let sky_up = mix(vec3<f32>(0.4, 0.44, 0.5), vec3<f32>(0.3, 0.4, 0.58), sun);
    let sky_dn = mix(vec3<f32>(0.16, 0.15, 0.14), vec3<f32>(0.2, 0.16, 0.12), sun);
    let sky = mix(sky_dn, sky_up, n.z * 0.5 + 0.5);
    let ao = mix(0.45, 1.0, clamp(in.world_pos.z / (0.9 * scale) + 0.15, 0.0, 1.0)) * baked_ao;
    // Reflected sky for metals and glass.
    let r = reflect(-v, n);
    // (The ground it mirrors lies in the machine's own shadow.)
    let under = mix(1.0, 0.35, smoothstep(0.05, 0.5, -r.z));
    let env = environment(in.world_pos, r) * under;
    let fres = f0 + (1.0 - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    color += diffuse * sky * ao + env * fres * (1.0 - rough) * ao;
    // The clear coat lies level over the paint's fine grain.
    let coat_n = normalize(mix(smooth_n, n, 0.3));
    color += environment(in.world_pos, reflect(-v, coat_n)) * under * coat_f * coat * ao;

    // Screens and lit gauges.
    color += base * object.layers2.z * glow * 2.5;

    // Glass: let the interior show through, but keep reflections strong.
    let alpha = clamp(object.base_color.a + (1.0 - object.base_color.a) * fres.x * 2.0, 0.0, 1.0);
    return vec4<f32>(encode(aces(color * globals.options.y)), alpha);
}
