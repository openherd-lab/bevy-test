// StandardMaterial's vertex shader plus wind. In these meshes uv.x says how far
// a vertex sways and uv.y how much it flutters; there are no textures.
import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

// xy: wind direction on XZ, z: strength in metres, w: speed.
@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> wind: vec4<f32>;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));

    // Slow gusts travel over the meadow; a faster ripple rides on them.
    let t = globals.time * wind.w;
    let along = dot(p.xz, wind.xy);
    let across = dot(p.xz, vec2<f32>(-wind.y, wind.x));
    let gust = 0.55 + 0.45 * sin(along * 0.16 - t * 0.9 + sin(across * 0.11) * 1.7);
    let ripple = sin(along * 1.3 - t * 2.6 + across * 0.7);
    let sway = v.uv.x * wind.z * gust * (1.0 + 0.45 * ripple);
    let flutter = v.uv.y * wind.z * gust * 0.35
        * sin(t * 6.5 + p.x * 9.1 + p.y * 7.3 + p.z * 8.7);
    p.x += wind.x * sway + flutter;
    p.z += wind.y * sway - flutter * 0.6;
    p.y -= abs(sway) * v.uv.x * 0.12;

    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, packed.instance_index);
    @if(VERTEX_UVS_A)
    out.uv = v.uv;
    @if(VERTEX_COLORS)
    out.color = v.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, world_from_local[3]);
    return out;
}

// At the edge of a triangle, antialiasing shades some pixels at a point just outside it, where a
// colour that darkens towards the edge is below zero. Without this they'd be black and blue dots.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var v = in;
    @if(VERTEX_COLORS)
    v.color = max(in.color, vec4<f32>(0.0));
    let pbr = pbr_input_from_standard_material(v, is_front);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
