// The lake. StandardMaterial gives it sunlight, shadows and fog; this adds
// ripples, a colour that deepens with the water, foam at the shore and a
// reflected sky. uv.x is the depth of the water in metres.
import bevy_test::sky_colour::sky_colour;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Lake {
    shallow: vec4<f32>,
    deep: vec4<f32>,
    // The ellipse of the shoreline on XZ: centre, radii.
    shore: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> lake: Lake;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Value noise: x is the value, yz its slope.
fn noise(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    let k = a - b - c + d;
    return vec3<f32>(
        a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y,
        du * (vec2<f32>(b - a, c - a) + k * u.yx),
    );
}

// What the water mirrors in direction `r`: the sky, or the wood on the shore that way. The
// wood isn't rendered again: we find where the ray crosses the shore and how high it is there.
fn mirrored(p: vec2<f32>, r: vec3<f32>) -> vec3<f32> {
    let flat_length = max(length(r.xz), 1e-4);
    let d = r.xz / flat_length;
    let radii = lake.shore.zw + 4.0;
    let q = (p - lake.shore.xy) / radii;
    let e = d / radii;
    let ee = dot(e, e);
    let qe = dot(q, e);
    let reach = (-qe + sqrt(max(qe * qe - ee * (dot(q, q) - 1.0), 0.0))) / ee;
    let hit = p + d * reach;

    // Pointed tops at two spacings. Behind the clearing on the south shore the wood stands further back.
    let s = dot(hit, vec2<f32>(-d.y, d.x));
    let tops = max(1.0 - abs(fract(s * 0.31) - 0.5) * 2.4 + noise(vec2<f32>(floor(s * 0.31), 3.0)).x * 0.7,
                   0.75 - abs(fract(s * 0.23 + 0.4) - 0.5) * 1.5);
    let near = 1.0 - smoothstep(-22.0, -8.0, hit.y) * (1.0 - smoothstep(20.0, 34.0, abs(hit.x)));
    let height = 6.5 + 6.5 * tops;
    let climb = max(r.y, 0.0) / flat_length * (reach + mix(42.0, 5.0, near));
    let sky = sky_colour(normalize(vec3<f32>(r.x, abs(r.y), r.z)));
    let haze = sky_colour(normalize(vec3<f32>(d.x, 0.02, d.y)));
    let trees = mix(vec3<f32>(0.022, 0.036, 0.018), haze, 1.0 - exp(-reach * 0.0035));
    return mix(trees, sky, smoothstep(height - 0.9, height + 0.9, climb));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let t = globals.time;
    let depth = in.uv.x;

    // Layers of ripples drifting different ways; far away they'd only shimmer, so they fade.
    let far = length(in.world_position.xyz - view.world_position);
    let a = noise(p * 0.55 + vec2<f32>(t * 0.22, t * 0.13));
    let b = noise(vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 1.7 - vec2<f32>(t * 0.33, t * -0.21));
    let c = noise(vec2<f32>(p.x * 0.6 + p.y * 0.8, p.y * 0.6 - p.x * 0.8) * 5.0 + vec2<f32>(t * 0.6, t * 0.45));
    let slope_b = vec2<f32>(b.y * 0.8 + b.z * 0.6, b.z * 0.8 - b.y * 0.6);
    let slope_c = vec2<f32>(c.y * 0.6 - c.z * 0.8, c.y * 0.8 + c.z * 0.6);
    let calm = smoothstep(0.0, 0.8, depth) * 0.7 + 0.3;
    let slope = a.yz * 0.045
        + slope_b * 0.045 / (1.0 + far * 0.02)
        + slope_c * 0.035 / (1.0 + far * 0.08);
    let n = normalize(vec3<f32>(-slope.x * calm, 1.0, -slope.y * calm));
    pbr.N = n;

    let deepness = 1.0 - exp(-max(depth, 0.0) * 1.1);
    var color = mix(lake.shallow.rgb, lake.deep.rgb, deepness);
    var alpha = mix(0.25, 0.94, 1.0 - exp(-max(depth, 0.0) * 1.9));

    // Two thin lines of foam breathe in and out at the shore.
    let wobble = (a.x - 0.5) * 0.14 + (b.x - 0.5) * 0.06;
    let edge = depth + wobble + 0.025 * sin(t * 0.8 + a.x * 6.0);
    let lace = smoothstep(0.35, 0.65, c.x * 0.6 + b.x * 0.4);
    let foam = max(
        1.0 - smoothstep(0.015, 0.06, edge),
        (1.0 - smoothstep(0.0, 0.03, abs(edge - 0.13))) * lace * 0.6,
    ) * 0.65;
    color = mix(color, vec3<f32>(0.85, 0.87, 0.84), foam);

    // Fresnel: glancing views mirror the sky, steep ones see into the water.
    let facing = clamp(dot(n, pbr.V), 0.0, 1.0);
    let mirror = (0.02 + 0.98 * pow(1.0 - facing, 5.0)) * (1.0 - foam);
    alpha = max(max(alpha, foam), mirror);

    pbr.material.base_color = vec4<f32>(color, 1.0);
    var lit = apply_pbr_lighting(pbr);

    let r = reflect(-pbr.V, n);
    let sky = mirrored(p, r);
    lit = vec4<f32>(mix(lit.rgb, sky, mirror), 1.0);

    // Hide the hard line where the surface meets the ground.
    alpha *= smoothstep(-0.02, 0.02, depth);

    var out: FragmentOutput;
    lit = main_pass_post_lighting_processing(pbr, lit);
    out.color = vec4<f32>(lit.rgb, alpha);
    return out;
}
