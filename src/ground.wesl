// The ground up close: grain, tufts and a ragged edge to the footpaths, on top of the mesh's colours.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1130));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.13);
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz + 300.0;
    let distance = length(view.world_position - in.world_position.xyz);

    // Fine detail fades out before it gets small enough to flicker.
    let near = 1.0 - smoothstep(8.0, 30.0, distance);
    let middle = 1.0 - smoothstep(40.0, 110.0, distance);
    let coarse = noise(p * 1.7) * 0.6 + noise(p * 4.3) * 0.4;
    let fine = noise(p * 19.0) * 0.55 + noise(p * 43.0) * 0.45;

    // The mesh keeps how much of a footpath this is in alpha.
    let trodden = smoothstep(0.42, 0.62, in.color.a + (coarse - 0.5) * 0.55 * middle + (fine - 0.5) * 0.25 * near);
    let earth = mix(vec3<f32>(0.200, 0.145, 0.092), vec3<f32>(0.330, 0.255, 0.170), coarse);
    var color = mix(pbr_input.material.base_color.rgb, earth, trodden);
    // Small pebbles on the path.
    let pebble = smoothstep(0.74, 0.82, noise(p * 9.0)) * trodden * near;
    color = mix(color, vec3<f32>(0.40, 0.37, 0.33), pebble * 0.6);
    color *= 1.0 + (coarse - 0.5) * 0.45 * middle + (fine - 0.5) * 0.55 * near;

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        vec4<f32>(color, 1.0),
    );

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
