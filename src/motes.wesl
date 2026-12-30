//! Pollen drifting around whoever looks, glowing against the sun. Each quad's place is worked out
//! here, in a box that wraps around the camera, so nothing moves on the processor.

import bevy_pbr::render::mesh_view_bindings::{globals, view};
import bevy_test::sky_colour::SUN;

const BOX: vec3<f32> = vec3<f32>(26.0, 9.0, 26.0);

struct Vertex {
    /// Where in the box, 0 to 1.
    @location(0) seed: vec3<f32>,
    /// Which corner of the quad, -1 to 1.
    @location(1) corner: vec2<f32>,
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) colour: vec3<f32>,
}

@vertex
fn vertex(in: Vertex) -> Mote {
    let t = globals.time;
    let phase = in.seed * 6.283;
    let eye = view.world_position;
    var at = in.seed * BOX + vec3<f32>(0.22, 0.03, 0.10) * t;
    at += vec3<f32>(
        sin(t * 0.31 + phase.y) + 0.4 * sin(t * 0.83 + phase.z),
        0.5 * sin(t * 0.43 + phase.x),
        cos(t * 0.27 + phase.z) + 0.4 * cos(t * 0.71 + phase.x),
    ) * 0.6;
    // Wrap into the box around the eye.
    let from_eye = (fract((at - eye) / BOX + 0.5) - 0.5) * BOX;

    let distance = length(from_eye);
    let size = mix(0.008, 0.022, fract(in.seed.x * 91.7));
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let world = eye + from_eye + (right * in.corner.x + up * in.corner.y) * size;

    // Light passes through them towards the sun. They fade near the eye and at the box's edge.
    let towards = max(dot(from_eye / max(distance, 0.001), SUN), 0.0);
    let glow = 0.16 + 2.4 * pow(towards, 5.0);
    let fade = smoothstep(0.6, 2.0, distance) * (1.0 - smoothstep(8.0, 12.5, distance));
    let twinkle = 0.65 + 0.35 * sin(t * 1.7 + phase.x * 5.0);

    var out: Mote;
    out.position = view.clip_from_world * vec4<f32>(world, 1.0);
    out.corner = in.corner;
    out.colour = vec3<f32>(1.0, 0.72, 0.38) * glow * fade * twinkle;
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let soft = 1.0 - smoothstep(0.1, 1.0, length(in.corner));
    // Alpha 0 with premultiplied blending only adds light.
    return vec4<f32>(in.colour * soft, 0.0);
}
