//! The photo studio: a key and a rim light, soft surroundings, and how light
//! spreads under the skin.

use std::f64::consts::PI;

use glam::{DMat4, DVec3, DVec4};

use crate::uniforms::Uniforms;

/// Sphere that holds everything that casts shadows (m).
pub const VOLUME_CENTER: DVec3 = DVec3::new(0.0, 0.2, 0.0);
pub const VOLUME_RADIUS: f64 = 0.36;
/// Apparent size of the key light (tangent of its radius).
pub const KEY_SIZE: f64 = 0.14;

const KEY: DVec3 = DVec3::new(-0.45, 0.62, 0.64);
const KEY_COLOR: [f64; 3] = [1.28, 1.2, 1.1];
const RIM: DVec3 = DVec3::new(0.35, 0.55, -0.76);
const RIM_COLOR: [f64; 3] = [0.52, 0.55, 0.58];
const AMBIENT: [f64; 3] = [0.02, 0.021, 0.025];

/// Soft light source: direction, sharpness and color.
struct Lobe(DVec3, f64, [f64; 3]);

const LOBES: [Lobe; 5] = [
    // Fill softbox
    Lobe(DVec3::new(0.78, 0.1, 0.62), 4.5, [0.7, 0.74, 0.84]),
    // Ceiling
    Lobe(DVec3::new(0.0, 1.0, 0.2), 1.6, [0.16, 0.165, 0.18]),
    // Light bounced off the floor
    Lobe(DVec3::new(0.0, -1.0, 0.45), 2.2, [0.12, 0.095, 0.075]),
    // Rim strips, left and right
    Lobe(DVec3::new(-0.8, 0.25, -0.55), 9.0, [0.3, 0.315, 0.34]),
    Lobe(DVec3::new(0.82, 0.3, -0.5), 9.0, [0.3, 0.315, 0.34]),
];

/// Direction towards the key light, relative to the camera.
pub fn key_direction() -> DVec3 {
    KEY.normalize()
}

/// Direction towards the rim light, relative to the camera.
pub fn rim_direction() -> DVec3 {
    RIM.normalize()
}

/// Set the direct lights and the diffuse surroundings.
pub fn set_lights(uniforms: &mut Uniforms, diffuse: &[f64; 27]) {
    uniforms
        .set("uKeyDirection", &key_direction().to_array())
        .set("uKeyColor", &KEY_COLOR)
        .set("uRimDirection", &rim_direction().to_array())
        .set("uRimColor", &RIM_COLOR)
        .set("uShDiffuse", diffuse);
}

/// Set the surroundings that glossy surfaces reflect.
pub fn set_environment(uniforms: &mut Uniforms) {
    let axes = LOBES.map(|Lobe(axis, sharpness, _)| axis.normalize().extend(sharpness).to_array());
    let colors = LOBES.map(|Lobe(_, _, color)| color);
    uniforms
        .set("uEnvLobes", axes.as_flattened())
        .set("uEnvLobeColors", colors.as_flattened())
        .set("uEnvAmbient", &AMBIENT);
}

/// Evenly spread unit directions (spherical Fibonacci lattice).
pub fn directions(count: usize) -> impl Iterator<Item = DVec3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..count).map(move |index| {
        let y = 1.0 - (2 * index + 1) as f64 / count as f64;
        let radius = (1.0 - y * y).max(0.0).sqrt();
        let (sin, cos) = (index as f64 * golden).sin_cos();
        DVec3::new(radius * cos, y, radius * sin)
    })
}

/// Diffuse light from the surroundings as spherical harmonics, in the order
/// and scale the shaders evaluate them.
pub fn diffuse_harmonics() -> [f64; 27] {
    const SAMPLES: usize = 8192;
    const BASIS: [f64; 9] = [
        0.282095, 0.488603, 0.488603, 0.488603, 1.092548, 1.092548, 0.315392, 1.092548, 0.546274,
    ];
    let lobes = LOBES.map(|Lobe(axis, sharpness, color)| (axis.normalize(), sharpness, color));
    let mut sums = [0.0; 27];
    for direction in directions(SAMPLES) {
        let DVec3 { x, y, z } = direction;
        let mut radiance = DVec3::from(AMBIENT);
        for (axis, sharpness, color) in lobes {
            radiance += DVec3::from(color) * (sharpness * (axis.dot(direction) - 1.0)).exp();
        }
        let shape = [
            1.0,
            y,
            z,
            x,
            x * y,
            y * z,
            3.0 * z * z - 1.0,
            x * z,
            x * x - y * y,
        ];
        for k in 0..27 {
            sums[k] += radiance[k % 3] * shape[k / 3];
        }
    }
    std::array::from_fn(|k| {
        // Spread by the cosine law, per harmonic band.
        let spread = [1.0, 2.0 / 3.0, 0.25][[0, 1, 1, 1, 2, 2, 2, 2, 2][k / 3]];
        sums[k] * 4.0 * PI / SAMPLES as f64 * BASIS[k / 3].powi(2) * spread
    })
}

/// Matrix of a parallel light that covers the whole volume.
pub fn light_matrix(towards: DVec3) -> DMat4 {
    let DVec3 { x, y, z } = towards;
    // Must match `basis` in occlusion.frag.
    let sign = if z >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (sign + z);
    let b = x * y * a;
    let tangent = DVec3::new(1.0 + sign * x * x * a, sign * b, -sign * x);
    let bitangent = DVec3::new(b, sign + y * y * a, -y);
    let row = |axis: DVec3| (axis / VOLUME_RADIUS).extend(-axis.dot(VOLUME_CENTER) / VOLUME_RADIUS);
    DMat4::from_cols(row(tangent), row(bitangent), row(-towards), DVec4::W).transpose()
}

/// Side of the skin light table.
pub const SKIN_TABLE: usize = 64;

/// How light falls off on skin (sRGB-like square roots, RGBA): columns by the
/// angle to the light, rows by curvature from 0 to 1/mm.
pub fn skin_table() -> Vec<u8> {
    // How far red, green and blue travel under the skin: variance (mm2) and weights.
    const PROFILE: [(f64, [f64; 3]); 6] = [
        (0.0064, [0.233, 0.455, 0.649]),
        (0.0484, [0.1, 0.336, 0.344]),
        (0.187, [0.118, 0.198, 0.0]),
        (0.567, [0.113, 0.007, 0.007]),
        (1.99, [0.358, 0.004, 0.0]),
        (7.41, [0.078, 0.0, 0.0]),
    ];
    const SAMPLES: usize = 96;
    let fraction = |index: usize| index as f64 / (SKIN_TABLE - 1) as f64;
    let mut table = Vec::with_capacity(SKIN_TABLE * SKIN_TABLE * 4);
    for row in 0..SKIN_TABLE {
        let curvature = fraction(row);
        // Weight of each angle around the ring of skin, per color.
        let mut kernel: Vec<(f64, [f64; 3])> = Vec::new();
        if row > 0 {
            for (variance, weights) in PROFILE {
                let extent = (6.0 * variance.sqrt() * curvature * 1.05).min(PI);
                let step = 2.0 * extent / (SAMPLES - 1) as f64;
                for index in 0..SAMPLES {
                    let angle = -extent + index as f64 * step;
                    let distance = 2.0 / curvature * (angle.abs() / 2.0).sin();
                    let end = if index == 0 || index == SAMPLES - 1 {
                        0.5
                    } else {
                        1.0
                    };
                    let weight = end * step * (-distance * distance / (2.0 * variance)).exp()
                        / (2.0 * PI * variance);
                    kernel.push((angle, weights.map(|channel| channel * weight)));
                }
            }
        }
        for column in 0..SKIN_TABLE {
            let cosine = fraction(column) * 2.0 - 1.0;
            let theta = cosine.acos();
            let mut light = DVec3::ZERO;
            let mut total = DVec3::ZERO;
            for &(angle, weights) in &kernel {
                let weights = DVec3::from(weights);
                light += weights * (theta + angle).cos().max(0.0);
                total += weights;
            }
            let light = if row > 0 {
                light / total
            } else {
                DVec3::splat(cosine.max(0.0))
            };
            let encode = |value: f64| (value.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
            table.extend([encode(light.x), encode(light.y), encode(light.z), 255]);
        }
    }
    table
}
