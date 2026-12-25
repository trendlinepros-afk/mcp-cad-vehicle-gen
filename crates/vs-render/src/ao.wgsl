// Ambient occlusion from the depth buffer, multiplied over the finished
// picture: the soft darkening where parts meet that makes a model sit
// together instead of looking pasted on.

struct Ao {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    // x: radius (m), y: strength, zw: target size in pixels.
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> ao: Ao;
@group(0) @binding(1) var depth_tex: texture_depth_multisampled_2d;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn depth_at(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(ao.params.zw);
    return textureLoad(depth_tex, clamp(px, vec2<i32>(0), size - 1), 0);
}

fn world_at(px: vec2<f32>, d: f32) -> vec3<f32> {
    let ndc = vec2<f32>(px.x / ao.params.z * 2.0 - 1.0, 1.0 - px.y / ao.params.w * 2.0);
    let w = ao.inv_view_proj * vec4<f32>(ndc, d, 1.0);
    return w.xyz / w.w;
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = frag.xy;
    let d = depth_at(vec2<i32>(px));
    if (d >= 1.0) {
        return vec4<f32>(1.0);
    }
    let p = world_at(px, d);
    // Normal from neighbours, taking the nearer side at each edge.
    let dl = depth_at(vec2<i32>(px) + vec2<i32>(-1, 0));
    let dr = depth_at(vec2<i32>(px) + vec2<i32>(1, 0));
    let du = depth_at(vec2<i32>(px) + vec2<i32>(0, -1));
    let dd = depth_at(vec2<i32>(px) + vec2<i32>(0, 1));
    var ddx = world_at(px + vec2<f32>(1.0, 0.0), dr) - p;
    if (abs(dl - d) < abs(dr - d)) { ddx = p - world_at(px - vec2<f32>(1.0, 0.0), dl); }
    var ddy = world_at(px + vec2<f32>(0.0, 1.0), dd) - p;
    if (abs(du - d) < abs(dd - d)) { ddy = p - world_at(px - vec2<f32>(0.0, 1.0), du); }
    let n = normalize(cross(ddy, ddx));

    let radius = ao.params.x;
    var t = normalize(cross(n, vec3<f32>(0.0, 0.0, 1.0) + vec3<f32>(0.001, 0.002, 0.0)));
    if (abs(n.z) > 0.99) { t = vec3<f32>(1.0, 0.0, 0.0); }
    let b = cross(n, t);
    let spin = hash2(px) * 6.2831853;
    var occ = 0.0;
    const N = 20;
    for (var i = 0; i < N; i++) {
        let fi = f32(i);
        // Spiral over the hemisphere, more samples close in.
        let u = (fi + 0.5) / f32(N);
        let ang = fi * 2.3999632 + spin;
        let rr = sqrt(u);
        let h = sqrt(1.0 - rr * rr * 0.92);
        let dir = t * cos(ang) * rr + b * sin(ang) * rr + n * h;
        let s = p + n * radius * 0.02 + dir * radius * (0.25 + 0.75 * u);
        let c = ao.view_proj * vec4<f32>(s, 1.0);
        let ndc = c.xyz / c.w;
        let spx = vec2<f32>((ndc.x * 0.5 + 0.5) * ao.params.z, (0.5 - ndc.y * 0.5) * ao.params.w);
        let sd = depth_at(vec2<i32>(spx));
        if (sd < ndc.z) {
            // Something stands in front of the sample: counts only if it
            // is close by, not a far object passing in front.
            let q = world_at(spx, sd);
            let near = 1.0 - smoothstep(radius * 0.8, radius * 2.0, length(q - p));
            occ += near;
        }
    }
    let a = 1.0 - ao.params.y * pow(occ / f32(N), 1.15);
    return vec4<f32>(vec3<f32>(clamp(a, 0.0, 1.0)), 1.0);
}
