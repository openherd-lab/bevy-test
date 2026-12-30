//! The colour of the sky in a direction, without the sun's disc and the clouds. In a library of its
//! own so the water can reflect the same sky: `import bevy_test::sky_colour::sky_colour;`
//! Keep in step with `sky_light` in sky.rs.

/// Same as `layout::sun_direction()`.
const SUN: vec3<f32> = vec3<f32>(0.5013, 0.2707, -0.8221);

/// `dir` is a unit vector away from the eye. 1.0 is about the brightness of white paper.
fn sky_colour(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    let towards = max(dot(dir, SUN), 0.0);
    // How much of the horizon's warmth is on the sun's side.
    let side = 0.5 + 0.5 * dot(normalize(dir.xz + vec2<f32>(1e-5)), normalize(SUN.xz));

    let zenith = vec3<f32>(0.10, 0.24, 0.56);
    let middle = mix(vec3<f32>(0.34, 0.42, 0.62), vec3<f32>(0.80, 0.54, 0.46), side);
    let horizon = mix(vec3<f32>(0.62, 0.46, 0.50), vec3<f32>(1.45, 0.72, 0.30), side * side);

    var sky = mix(horizon, middle, smoothstep(0.0, 0.26, up));
    sky = mix(sky, zenith, smoothstep(0.14, 0.85, up));
    // The glow around the sun.
    sky += vec3<f32>(1.0, 0.55, 0.22) * (0.45 * pow(towards, 7.0) + 0.9 * pow(towards, 48.0));
    return sky;
}
