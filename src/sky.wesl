//! The sky dome: gradient, sun and drifting clouds.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, view},
};
import bevy_test::sky_colour::{SUN, sky_colour};

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1130));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x * 7.13);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn fbm(p: vec2<f32>) -> f32 {
    var q = p;
    var sum = 0.0;
    var amplitude = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * noise(q);
        q = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * q + vec2<f32>(7.3, 3.1);
        amplitude *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let towards = max(dot(dir, SUN), 0.0);
    var colour = sky_colour(dir);

    // The sun: a soft disc, a little larger than life. It's measured on the screen and not in the
    // sky, because a wide view would stretch it into an egg near the edge.
    let sun = view.clip_from_world * vec4<f32>(view.world_position + SUN * 100.0, 1.0);
    if (sun.w > 0.0) {
        let half_size = view.viewport.zw * 0.5;
        let here = (in.position.xy - view.viewport.xy - half_size) * vec2<f32>(1.0, -1.0);
        let off = length(here - sun.xy / sun.w * half_size);
        // Pixels for one radian, in the middle of the view.
        let radian = view.clip_from_view[1][1] * half_size.y;
        colour += vec3<f32>(30.0, 17.0, 7.0) * (1.0 - smoothstep(0.0185, 0.0240, off / radian));
    }

    if (dir.y > 0.01) {
        // A flat layer of cloud, stretched along the wind.
        let p = dir.xz / (dir.y + 0.12);
        let drift = vec2<f32>(globals.time * 0.006, globals.time * 0.002);
        let q = p * vec2<f32>(0.75, 1.5) + drift + vec2<f32>(4.0, 1.7);
        let shape = fbm(q + 0.6 * fbm(q * 1.3));
        let density = smoothstep(0.46, 0.80, shape);
        // Thicker towards the sun means darker here: the light comes from behind.
        let further = fbm(q + 0.16 * normalize(SUN.xz) + 0.6 * fbm(q * 1.3));
        let lit = clamp(0.55 + 2.6 * (shape - further), 0.0, 1.0);
        let shade = mix(vec3<f32>(0.42, 0.36, 0.48), vec3<f32>(0.62, 0.42, 0.42), towards);
        let light = mix(vec3<f32>(0.98, 0.72, 0.62), vec3<f32>(1.75, 1.0, 0.52), pow(towards, 3.0));
        let cloud = mix(shade, light, lit);
        let cover = density * 0.85 * smoothstep(0.01, 0.16, dir.y);
        colour = mix(colour, cloud, cover);
    }
    return vec4<f32>(colour, 1.0);
}
