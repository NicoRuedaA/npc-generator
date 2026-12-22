//! Jersey, glasses and hair bun, fitted to the reconstructed head.

use std::f64::consts::{PI, TAU};

use crate::math::{Vec3, add, cross, length, normalize_or, scale, sub, wide};
use crate::mesh::Mesh;
use crate::model::{Model, smooth_normals};
use crate::{Presentation, Profile, Trait};

const BUN_RADIUS: f64 = 0.03;

/// Jersey torso and the plane where the neck enters its collar.
#[derive(Clone, Debug)]
pub struct Bust {
    pub mesh: Mesh,
    /// Height (m) at depth `collar_z`; the plane slopes down towards the front.
    pub collar_height: f64,
    pub collar_z: f64,
}

/// Shape of the shoulders.
struct Build {
    half_width: f64,
    half_depth: f64,
    /// Exponent of the outline seen from above: 2 is an ellipse.
    squareness: f64,
    /// Fall from the neck to the end of the shoulders (m).
    shoulder_drop: f64,
    /// Extra fall per ring: rounds the edges off.
    slope: [f64; 11],
}

impl Build {
    fn of(profile: &Profile) -> Self {
        let Some(variation) = profile.variation() else {
            return Self {
                half_width: 0.215,
                half_depth: 0.115,
                squareness: 3.2,
                shoulder_drop: 0.020,
                slope: [0.0; 11],
            };
        };
        let full = f64::from(variation.get(Trait::Fullness)) / f64::from(Trait::MAX) - 0.5;
        let half_width = match profile.presentation() {
            Presentation::Masculine => 0.222,
            Presentation::Feminine => 0.188,
            Presentation::Neutral => 0.205,
        };
        Self {
            half_width: half_width + 0.02 * full,
            half_depth: 0.112 + 0.03 * full,
            squareness: 2.15,
            shoulder_drop: 0.034,
            slope: [
                0.0, 0.0, 0.0, 0.0, 0.0, 0.002, 0.008, 0.019, 0.031, 0.036, 0.0,
            ],
        }
    }
}

/// Vertices per jersey ring.
pub const BUST_SEGMENTS: usize = 128;
/// Forward slope of the collar plane.
const COLLAR_SLOPE: f64 = 0.12;

impl Bust {
    /// Height (m) of a point above the collar plane.
    pub(crate) fn above_collar(&self, [_, y, z]: Vec3) -> f64 {
        y + COLLAR_SLOPE * (z - self.collar_z) - self.collar_height
    }

    pub(crate) fn fit(
        neck: &[usize],
        positions: &[Vec3],
        skin: &[[u32; 3]],
        profile: &Profile,
    ) -> Self {
        let build = Build::of(profile);
        let count = neck.len() as f64;
        let average = |axis: usize| neck.iter().map(|&v| positions[v][axis]).sum::<f64>() / count;
        let (cx, cz) = (average(0), average(2));
        let top = neck
            .iter()
            .map(|&v| positions[v][1])
            .fold(f64::NEG_INFINITY, f64::max);
        let mut bust = Self {
            mesh: Mesh::default(),
            collar_height: top + 0.014,
            collar_z: cz,
        };

        // Where the collar plane cuts the neck, as (angle, radius) around its axis.
        let mut cuts: Vec<(f64, f64)> = Vec::new();
        for triangle in skin {
            for edge in 0..3 {
                let a = positions[triangle[edge] as usize];
                let b = positions[triangle[(edge + 1) % 3] as usize];
                let (da, db) = (bust.above_collar(a), bust.above_collar(b));
                if (da < 0.0) == (db < 0.0) {
                    continue;
                }
                let t = da / (da - db);
                let x = a[0] + (b[0] - a[0]) * t - cx;
                let z = a[2] + (b[2] - a[2]) * t - cz;
                cuts.push((x.atan2(z), x.hypot(z)));
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
        cuts.insert(0, (last.0 - TAU, last.1));
        cuts.push((first.0 + TAU, first.1));
        let neckline: Vec<Vec3> = (0..BUST_SEGMENTS)
            .map(|index| {
                let angle = -PI + index as f64 / BUST_SEGMENTS as f64 * TAU;
                let next = 1 + cuts[1..].partition_point(|cut| cut.0 < angle);
                let (left, right) = (cuts[next - 1], cuts[next]);
                let t = (angle - left.0) / (right.0 - left.0).max(1e-9);
                let radius = left.1 + (right.1 - left.1) * t;
                [
                    cx + angle.sin() * radius,
                    bust.collar_height - COLLAR_SLOPE * angle.cos() * radius,
                    cz + angle.cos() * radius,
                ]
            })
            .collect();

        // blend towards the shoulders, drop, outward offset (0 = shoulder ring), texture v
        const RINGS: [[f64; 4]; 11] = [
            [0.0, 0.001, 0.0008, 0.0],
            [0.0, -0.001, 0.0025, 0.015],
            [0.0, 0.009, 0.003, 0.085],
            [0.025, 0.011, 0.0025, 0.11],
            [0.07, 0.012, 0.001, 0.14],
            [0.3, 0.003, 0.0, 0.3],
            [0.62, 0.005, 0.0, 0.5],
            [0.84, 0.008, 0.0, 0.64],
            [0.95, 0.018, 0.0, 0.74],
            [1.0, 0.065, 0.0, 0.84],
            [1.0, 0.22, 0.0, 1.0],
        ];
        let round = |value: f64| value.signum() * value.abs().powf(2.0 / build.squareness);
        let mut points = Vec::with_capacity(RINGS.len() * BUST_SEGMENTS);
        for (row, [blend, drop, offset, v]) in RINGS.into_iter().enumerate() {
            let drop = drop + build.slope[row];
            for (index, &[x, y, z]) in neckline.iter().enumerate() {
                let (sin, cos) = (x - cx).atan2(z - cz).sin_cos();
                let shoulder_x = cx + build.half_width * round(sin);
                let shoulder_z = cz - 0.012 + build.half_depth * round(cos);
                let lateral = sin.abs().powf(1.6);
                let shoulder_y = bust.collar_height - 0.026 - build.shoulder_drop * lateral;
                let hang = if row == RINGS.len() - 1 {
                    1.0
                } else {
                    0.35 + 0.65 * lateral
                };
                points.push([
                    x + (shoulder_x - x) * blend + sin * offset,
                    if offset > 0.0 {
                        y - drop
                    } else {
                        (y - 0.012) + (shoulder_y - (y - 0.012)) * blend - drop * hang
                    },
                    z + (shoulder_z - z) * blend + cos * offset,
                ]);
                bust.mesh
                    .uvs
                    .push([(index as f64 / BUST_SEGMENTS as f64) as f32, v as f32]);
            }
        }
        let segments = BUST_SEGMENTS as u32;
        for row in 0..RINGS.len() as u32 - 1 {
            for index in 0..segments {
                let a = row * segments + index;
                let b = row * segments + (index + 1) % segments;
                let (c, d) = (a + segments, b + segments);
                bust.mesh.indices.extend([a, c, b, b, c, d]);
            }
        }
        bust.mesh.positions = points.iter().map(|&p| crate::math::narrow(p)).collect();
        let stored: Vec<Vec3> = bust.mesh.positions.iter().map(|&p| wide(p)).collect();
        bust.mesh.normals = smooth_normals(&stored, bust.mesh.indices.as_chunks::<3>().0);
        bust
    }
}

/// Tube around a polyline.
fn tube(points: &[Vec3], radius: f64, closed: bool, sides: usize, reference: Vec3) -> Mesh {
    let count = points.len();
    let mut mesh = Mesh::default();
    for (index, &point) in points.iter().enumerate() {
        let neighbor = |step: usize| {
            if closed {
                (index + count + step - 1) % count
            } else {
                (index + step).clamp(1, count) - 1
            }
        };
        let tangent = normalize_or(sub(points[neighbor(2)], points[neighbor(0)]), [0.0; 3]);
        let mut side = cross(tangent, reference);
        if length(side) < 1e-6 {
            side = cross(tangent, [1.0, 0.0, 0.0]);
        }
        let side = normalize_or(side, [0.0; 3]);
        let up = cross(side, tangent);
        for ring in 0..sides {
            let (sin, cos) = (ring as f64 / sides as f64 * TAU).sin_cos();
            let normal = add(scale(side, cos), scale(up, sin));
            let uv = [index as f64 / count as f64, ring as f64 / sides as f64];
            mesh.push(add(point, scale(normal, radius)), normal, uv);
        }
    }
    for index in 0..if closed { count } else { count - 1 } {
        let next = (index + 1) % count;
        for ring in 0..sides {
            let turn = (ring + 1) % sides;
            let [a, b, c, d] = [
                index * sides + ring,
                index * sides + turn,
                next * sides + ring,
                next * sides + turn,
            ]
            .map(|vertex| vertex as u32);
            mesh.indices.extend([a, c, b, b, c, d]);
        }
    }
    mesh
}

#[derive(Clone, Debug)]
pub struct Glasses {
    pub frames: Mesh,
    pub lenses: Mesh,
    /// Linear color of the frame.
    pub color: Vec3,
    /// 1 for metal, 0 for plastic.
    pub metal: f64,
}

/// A model of glasses.
struct Design {
    /// Size compared with the first one.
    width: f64,
    /// Height for its width.
    height: f64,
    /// 2 is an ellipse; more is squarer.
    corners: [f64; 2],
    /// Thickness of the rims (m).
    rim: f64,
    color: Vec3,
    metal: f64,
}

/// The first one is that of the original project.
static DESIGNS: [Design; 5] = [
    Design {
        width: 1.0,
        height: 0.66,
        corners: [3.2, 2.6],
        rim: 0.0013,
        color: [0.018, 0.016, 0.015],
        metal: 0.0,
    },
    // Round, thin metal
    Design {
        width: 0.9,
        height: 0.92,
        corners: [2.0, 2.0],
        rim: 0.0014,
        color: [0.3, 0.17, 0.06],
        metal: 1.0,
    },
    // Thick black plastic
    Design {
        width: 1.04,
        height: 0.74,
        corners: [4.5, 3.4],
        rim: 0.0021,
        color: [0.014, 0.013, 0.013],
        metal: 0.0,
    },
    // Tortoiseshell
    Design {
        width: 0.98,
        height: 0.82,
        corners: [2.7, 2.4],
        rim: 0.0018,
        color: [0.075, 0.03, 0.012],
        metal: 0.0,
    },
    // Low steel frame
    Design {
        width: 1.0,
        height: 0.56,
        corners: [5.0, 4.0],
        rim: 0.0014,
        color: [0.1, 0.105, 0.115],
        metal: 1.0,
    },
];

impl Glasses {
    /// Classic faces keep the glasses that the original gives them; others
    /// (`varied`, a random number) have their own, in front of strong brows.
    pub(crate) fn fit(
        model: &Model,
        positions: &[Vec3],
        landmarks: &[Vec3],
        varied: Option<u32>,
    ) -> Self {
        const UP: Vec3 = [0.0, 1.0, 0.0];
        const OUTLINE: usize = 40;
        struct Rim {
            side: f64,
            center: Vec3,
            half_width: f64,
            half_height: f64,
        }
        let (tilt_sin, tilt_cos) = 0.14f64.sin_cos();
        let plane = [0.0, tilt_sin, tilt_cos];
        let mut brow_front = landmarks[19][2].max(landmarks[24][2]);
        let design = &DESIGNS[varied.map_or(0, |random| random as usize % DESIGNS.len())];
        if varied.is_some() {
            let eye_width = (landmarks[45][0] - landmarks[42][0]).abs();
            let rim_top = (landmarks[37][1] + landmarks[44][1]) * 0.5 + eye_width * 0.6;
            brow_front = positions
                .iter()
                .filter(|[x, y, _]| (0.008..0.05).contains(&x.abs()) && (y - rim_top).abs() < 0.006)
                .fold(brow_front, |front, point| front.max(point[2] + 0.002));
        }
        let (mut frames, mut lenses) = (Mesh::default(), Mesh::default());
        let rims = [(-1.0, 36, 36, 39), (1.0, 42, 45, 42)].map(|(side, first, outer, inner)| {
            let eye = (first..first + 6).fold([0.0; 3], |sum, index| {
                add(sum, scale(landmarks[index], 1.0 / 6.0))
            });
            let width = (landmarks[outer][0] - landmarks[inner][0]).abs();
            let half_width = (width * 0.98 + 0.002) * design.width;
            let half_height = half_width * design.height;
            let center = [
                eye[0] + side * 0.0025,
                eye[1] + 0.0015,
                (brow_front + 0.004).max(eye[2] + 0.015),
            ];
            let outline: Vec<Vec3> = (0..OUTLINE)
                .map(|index| {
                    let (s, c) = (index as f64 / OUTLINE as f64 * TAU).sin_cos();
                    let x = half_width * c.signum() * c.abs().powf(2.0 / design.corners[0]);
                    let y = half_height
                        * s.signum()
                        * s.abs().powf(2.0 / design.corners[1])
                        * if s < 0.0 { 0.92 } else { 1.0 };
                    add(center, [x, y * tilt_cos, -y * tilt_sin])
                })
                .collect();
            frames.append(tube(&outline, design.rim, true, 7, plane));
            let mut lens = Mesh::default();
            lens.push(center, plane, [0.5, 0.5]);
            for (index, &point) in outline.iter().enumerate() {
                lens.push(
                    add(center, scale(sub(point, center), 0.97)),
                    plane,
                    [0.0, 0.0],
                );
                lens.indices
                    .extend([0, 1 + index as u32, 1 + ((index + 1) % OUTLINE) as u32]);
            }
            lenses.append(lens);
            Rim {
                side,
                center,
                half_width,
                half_height,
            }
        });

        let [right, left] = &rims;
        let bridge_y = (right.center[1] + left.center[1]) / 2.0 + right.half_height * 0.35;
        let bridge_z = (landmarks[28][2] + 0.004).max(right.center[2]);
        let start = right.center[0] + right.half_width;
        let end = left.center[0] - left.half_width;
        let bridge: Vec<Vec3> = (0..=8)
            .map(|index| {
                let t = f64::from(index) / 8.0;
                let lift = (PI * t).sin();
                [
                    start + (end - start) * t,
                    bridge_y + 0.003 * lift,
                    right.center[2] + (bridge_z - right.center[2]) * lift,
                ]
            })
            .collect();
        frames.append(tube(&bridge, design.rim - 0.0001, false, 6, UP));
        for rim in &rims {
            let (ear, contour) = if rim.side < 0.0 {
                ("rightEarTop", 0)
            } else {
                ("leftEarTop", 16)
            };
            let ear = positions[model.fixed_vertex(ear)];
            let start = [
                rim.center[0] + rim.side * rim.half_width,
                rim.center[1] + rim.half_height * 0.35,
                rim.center[2],
            ];
            let hinge = [start[0] + rim.side * 0.004, start[1], start[2] - 0.012];
            let side = rim.side * (landmarks[contour][0].abs() + 0.006).max(hinge[0].abs());
            let end = [ear[0] + rim.side * 0.004, ear[1] + 0.002, ear[2] - 0.006];
            let mut path = vec![start, hinge];
            path.extend((1..=6).map(|index| {
                let t = f64::from(index) / 6.0;
                [
                    side + (end[0] - side) * t * t,
                    hinge[1] + (end[1] - hinge[1]) * t,
                    hinge[2] + (end[2] - hinge[2]) * t,
                ]
            }));
            frames.append(tube(&path, design.rim - 0.0002, false, 6, UP));
        }
        Self {
            frames,
            lenses,
            color: design.color,
            metal: design.metal,
        }
    }
}

/// Core of a hair bun; its strands wind around it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bun {
    pub center: Vec3,
    pub radius: f64,
    /// Axis out of the head.
    pub normal: Vec3,
    pub base: Vec3,
    pub root: u32,
}

impl Bun {
    pub fn seat(base: Vec3, normal: Vec3, root: u32) -> Self {
        let center = add(base, scale(normal, BUN_RADIUS * 0.72));
        Self {
            center,
            radius: BUN_RADIUS,
            normal,
            base,
            root,
        }
    }

    pub fn core(&self) -> Mesh {
        const RINGS: u32 = 12;
        const SEGMENTS: u32 = 18;
        let mut mesh = Mesh::default();
        for ring in 0..=RINGS {
            let v = f64::from(ring) / f64::from(RINGS);
            for segment in 0..=SEGMENTS {
                let u = f64::from(segment) / f64::from(SEGMENTS);
                let ((sin_v, cos_v), (sin_u, cos_u)) = ((v * PI).sin_cos(), (u * TAU).sin_cos());
                let [x, y, z] = [sin_v * cos_u, cos_v, sin_v * sin_u];
                let offset = scale([x, y * 0.86, z * 0.92], self.radius);
                let normal = normalize_or([x, y / 0.86, z / 0.92], [0.0; 3]);
                mesh.push(add(self.center, offset), normal, [u, v]);
                if ring < RINGS && segment < SEGMENTS {
                    let a = ring * (SEGMENTS + 1) + segment;
                    let b = a + SEGMENTS + 1;
                    mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
        mesh
    }
}
