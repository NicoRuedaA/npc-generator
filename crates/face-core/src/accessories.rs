//! Glasses and hats from free models, fitted to each head.
//!
//! See `data/LICENSE-ACCESSORIES.txt` and `tools/build_accessories.py`.

use std::sync::OnceLock;

use crate::hair::HEAD_CENTER;
use crate::math::{
    Vec3, add, length, lerp, lerp3, narrow, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::Mesh;
use crate::outfit::Glasses;

const DATA: &[u8] = include_bytes!("../data/accessories.bin");
const NUMBERS: usize = 11;
/// What a vertex of a pair of glasses is made of.
const PAD: u8 = 3;
const LENS: u8 = 4;

struct Shape {
    /// Glasses: middle of the left lens (3), half of its width and height, where
    /// the temple starts (3) and where it bends over the ear (3). Hats: half
    /// width and depth of the opening, and height.
    numbers: [f64; NUMBERS],
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f64; 2]>,
    materials: &'static [u8],
    indices: Vec<u32>,
}

struct Shapes {
    glasses: Vec<Shape>,
    hats: Vec<Shape>,
}

fn shapes() -> &'static Shapes {
    static SHAPES: OnceLock<Shapes> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let mut data = DATA;
        let mut take = |count: usize| {
            let (taken, rest) = data.split_at(count);
            data = rest;
            taken
        };
        let word = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let counts = [word(take(4)), word(take(4))];
        let [glasses, hats] = counts.map(|count| {
            (0..count)
                .map(|_| {
                    let numbers = std::array::from_fn(|_| f64::from(f32::from_bits(word(take(4)))));
                    let [vertices, faces] = [word(take(4)), word(take(4))].map(|n| n as usize);
                    let short = |[a, b]: [u8; 2]| f64::from(i16::from_le_bytes([a, b]));
                    let positions = take(vertices * 6).as_chunks::<2>().0;
                    let normals = take(vertices * 3).as_chunks::<3>().0;
                    let materials = take(vertices);
                    let uvs = take(vertices * 4).as_chunks::<2>().0;
                    let indices = take(faces * 6).as_chunks::<2>().0;
                    let unsigned = |bytes: [u8; 2]| u16::from_le_bytes(bytes);
                    Shape {
                        numbers,
                        positions: (positions.as_chunks::<3>().0.iter())
                            .map(|point| point.map(|value| short(value) * 1e-5))
                            .collect(),
                        normals: (normals.iter())
                            .map(|normal| normal.map(|value| f64::from(value as i8) / 127.0))
                            .collect(),
                        uvs: (uvs.as_chunks::<2>().0.iter())
                            .map(|uv| uv.map(|value| f64::from(unsigned(value)) / 65535.0))
                            .collect(),
                        materials,
                        indices: indices.iter().map(|&i| unsigned(i).into()).collect(),
                    }
                })
                .collect()
        });
        Shapes { glasses, hats }
    })
}

/// Head that wears something.
pub(crate) struct Wearer<'a> {
    /// Vertices and skin triangles of the head model.
    pub points: &'a [Vec3],
    pub skin: &'a [[u32; 3]],
    pub is_ear: &'a [bool],
    pub landmarks: &'a [Vec3],
    /// Tops of the right and left ear, where they meet the head.
    pub ear_tops: [Vec3; 2],
}

impl Wearer<'_> {
    /// Points all over the skin without the ears, closer than the vertices.
    fn skin_points(&self) -> Vec<Vec3> {
        let mut result = Vec::with_capacity(self.skin.len() * 4);
        for triangle in self.skin {
            let corners = triangle.map(|vertex| vertex as usize);
            if corners.iter().any(|&vertex| self.is_ear[vertex]) {
                continue;
            }
            let [a, b, c] = corners.map(|vertex| self.points[vertex]);
            result.extend([a, lerp3(a, b, 0.5), lerp3(b, c, 0.5), lerp3(c, a, 0.5)]);
        }
        result
    }
}

/// Colors (linear) of metal and of plastic frames.
const METALS: [Vec3; 4] = [
    [0.83, 0.55, 0.23],
    [0.62, 0.63, 0.65],
    [0.13, 0.13, 0.145],
    [0.7, 0.42, 0.3],
];
const PLASTICS: [Vec3; 5] = [
    [0.012, 0.011, 0.011],
    [0.085, 0.034, 0.013],
    [0.014, 0.02, 0.042],
    [0.035, 0.032, 0.03],
    [0.06, 0.012, 0.014],
];

impl Glasses {
    /// One of the modelled pairs, picked and colored by `random`.
    pub(crate) fn wear(wearer: &Wearer, random: u32) -> Self {
        let designs = &shapes().glasses;
        let shape = &designs[random as usize % designs.len()];
        let metal = shape.materials.contains(&0);
        let pick = (random / designs.len() as u32) as usize;
        let color = if metal {
            METALS[pick % METALS.len()]
        } else {
            PLASTICS[pick % PLASTICS.len()]
        };
        // Brown or black covers on the ends of metal temples.
        let tips = PLASTICS[usize::from(pick / METALS.len() % 3 == 1)];

        let [cx, cy, cz, _, lens_height, hx, hy, hz, bx, by, bz] = shape.numbers;
        let landmarks = wearer.landmarks;
        let eye = |first: usize| {
            (first..first + 6).fold([0.0; 3], |sum, index| {
                add(sum, scale(landmarks[index], 1.0 / 6.0))
            })
        };
        let (right, left) = (eye(36), eye(42));
        let middle = lerp3(right, left, 0.5);
        let pupil = (left[0] - right[0]) / 2.0;
        let skin = wearer.skin_points();
        let temple = skin
            .iter()
            .filter(|p| (p[1] - middle[1]).abs() < 0.008 && p[2] < middle[2] - 0.012)
            .filter(|p| p[2] > middle[2] - 0.03)
            .map(|p| (p[0] - middle[0]).abs())
            .fold(0.0, f64::max);
        let size = (0.55 * pupil / cx + 0.45 * (temple + 0.003) / hx).clamp(0.88, 1.2);

        // The lower edge is closer to the cheeks than the upper to the brows.
        const TILT: f64 = 0.09;
        let front = |p: Vec3| {
            let up = (p[1] - cy) * size;
            [p[0] * size, up, (p[2] - cz) * size + up * TILT]
        };
        // How far the face comes forward, in squares of 2 mm.
        const CELL: f64 = 0.002;
        const WIDE: usize = 80;
        const HIGH: usize = 50;
        let cell = |x: f64, y: f64| {
            let u = ((x - middle[0]) / CELL + WIDE as f64 / 2.0) as usize;
            let v = ((y - middle[1]) / CELL + HIGH as f64 / 2.0) as usize;
            v.min(HIGH - 1) * WIDE + u.min(WIDE - 1)
        };
        let mut face = vec![f64::NEG_INFINITY; WIDE * HIGH];
        for &[x, y, z] in &skin {
            if (x - middle[0]).abs() < 0.078 && (y - middle[1]).abs() < 0.048 {
                for (dx, dy) in [
                    (0.0, 0.0),
                    (CELL, 0.0),
                    (-CELL, 0.0),
                    (0.0, CELL),
                    (0.0, -CELL),
                ] {
                    let highest = &mut face[cell(x + dx, y + dy)];
                    *highest = highest.max(z);
                }
            }
        }
        let rim: Vec<Vec3> = (shape.positions.iter().zip(shape.materials))
            .filter(|(p, material)| p[2] > hz && **material != PAD)
            .map(|(&p, _)| front(p))
            .collect();
        // As close to the face as they go, not far from the usual height.
        let usual = -0.0025 - (lens_height * size - 0.02).max(0.0) * 0.3;
        let (_, drop, depth) = (0..9)
            .map(|step| {
                let drop = usual + (f64::from(step) - 4.0) * 0.001;
                let depth = rim.iter().fold(middle[2] + 0.012, |depth, p| {
                    let skin = face[cell(middle[0] + p[0], middle[1] + drop + p[1])];
                    depth.max(skin + 0.0012 - p[2])
                });
                (depth + (drop - usual).abs() * 0.8, drop, depth)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or_default();
        let place = [middle[0], middle[1] + drop, depth];

        // Temples go from the front to the ears, around the head.
        let sides = [(-1.0, wearer.ear_tops[0]), (1.0, wearer.ear_tops[1])].map(|(side, ear)| {
            let hinge = add(place, front([side * hx, hy, hz]));
            let ear = add(ear, [side * 0.002, 0.002, -0.001]);
            let bulge = skin
                .iter()
                .filter_map(|p| {
                    let t = (hinge[2] - p[2]) / (hinge[2] - ear[2]);
                    let line = lerp3(hinge, ear, t);
                    let near = (0.06..0.94).contains(&t)
                        && (p[1] - line[1]).abs() < 0.005
                        && (p[0] - middle[0]) * side > 0.0;
                    near.then(|| (side * (p[0] - line[0]) + 0.0022) / (4.0 * t * (1.0 - t)))
                })
                .fold(0.0, f64::max);
            (hinge, ear, bulge.min(0.012))
        });
        let place_vertex = |p: Vec3| {
            if p[2] >= hz {
                return add(place, front(p));
            }
            let side = if p[0] < 0.0 { -1.0 } else { 1.0 };
            let (hinge, ear, bulge) = sides[usize::from(side > 0.0)];
            let t = (hz - p[2]) / (hz - bz);
            let line = [side * lerp(hx, bx, t), lerp(hy, by, t)];
            let offset = [(p[0] - line[0]) * size, (p[1] - line[1]) * size];
            let behind = (t - 1.0).max(0.0) * (hz - bz) * size;
            let target = lerp3(hinge, ear, t.min(1.0));
            let out = bulge * 4.0 * t.min(1.0) * (1.0 - t.min(1.0));
            [
                target[0] + offset[0] + side * (out - 0.1 * behind),
                target[1] + offset[1],
                target[2] - behind,
            ]
        };
        let (mut frames, mut lenses) = (Mesh::default(), Mesh::default());
        let mut names = Vec::with_capacity(shape.positions.len());
        for (vertex, &material) in shape.materials.iter().enumerate() {
            let mesh = if material == LENS {
                &mut lenses
            } else {
                &mut frames
            };
            names.push(mesh.positions.len() as u32);
            mesh.push(
                place_vertex(shape.positions[vertex]),
                shape.normals[vertex],
                shape.uvs[vertex],
            );
            mesh.surface.push([material.into(), 0.0, 0.0, 0.0]);
        }
        for triangle in shape.indices.as_chunks::<3>().0 {
            let mesh = if shape.materials[triangle[0] as usize] == LENS {
                &mut lenses
            } else {
                &mut frames
            };
            mesh.indices
                .extend(triangle.map(|vertex| names[vertex as usize]));
        }
        Self {
            frames,
            lenses,
            color,
            metal: metal.into(),
            tips,
        }
    }
}

/// Something worn on the head.
#[derive(Clone, Debug)]
pub struct Hat {
    /// `surface` has 1 for the ribbon and 0 for the rest.
    pub mesh: Mesh,
    /// Linear color of the cloth.
    pub color: [f64; 3],
    /// Brightness of the ribbon compared with the cloth.
    pub ribbon: f64,
    /// Which picture of cloth it has.
    pub cloth: usize,
}

/// How a hat sits.
struct Style {
    shape: usize,
    /// Turned around.
    back: bool,
    /// Height (m) of the edge over the eyebrows and over the ears.
    over: [f64; 2],
    /// 1 follows the head, 0 keeps its shape.
    snug: f64,
    ribbon: f64,
}

/// In the order of the values of [`crate::Feature::Headwear`], from 1 on.
static STYLES: [Style; 5] = [
    Style {
        shape: 0,
        back: false,
        over: [0.019, 0.010],
        snug: 0.0,
        ribbon: 1.0,
    },
    Style {
        shape: 0,
        back: true,
        over: [0.034, 0.008],
        snug: 0.0,
        ribbon: 1.0,
    },
    Style {
        shape: 1,
        back: false,
        over: [0.018, 0.004],
        snug: 0.8,
        ribbon: 1.0,
    },
    Style {
        shape: 2,
        back: false,
        over: [0.034, 0.014],
        snug: 0.0,
        ribbon: 1.25,
    },
    Style {
        shape: 3,
        back: false,
        over: [0.036, 0.016],
        snug: 0.0,
        ribbon: 0.22,
    },
];

/// Muted colors of cloth, linear.
const CLOTHS: [Vec3; 8] = [
    [0.014, 0.014, 0.016],
    [0.016, 0.026, 0.062],
    [0.36, 0.27, 0.17],
    [0.075, 0.082, 0.042],
    [0.2, 0.2, 0.205],
    [0.115, 0.014, 0.02],
    [0.55, 0.53, 0.48],
    [0.09, 0.05, 0.028],
];

const AROUND: usize = 48;
const UPWARDS: usize = 24;

/// A number for every direction from the middle of the head.
#[derive(Clone)]
struct Globe(Vec<f64>);

impl Globe {
    fn coordinates(direction: Vec3) -> (f64, f64) {
        let [x, y, z] = direction;
        let around = x.atan2(z) / std::f64::consts::TAU + 0.5;
        let up = (y / length(direction).max(1e-9)).clamp(-1.0, 1.0).acos() / std::f64::consts::PI;
        (around * AROUND as f64, up * UPWARDS as f64)
    }

    fn cell(direction: Vec3) -> usize {
        let (u, v) = Self::coordinates(direction);
        (v as usize).min(UPWARDS - 1) * AROUND + (u as usize) % AROUND
    }

    fn at(&self, direction: Vec3) -> f64 {
        let (u, v) = Self::coordinates(direction);
        let (u, v) = (u - 0.5 + AROUND as f64, (v - 0.5).max(0.0));
        let (column, row) = (u as usize, v as usize);
        let (s, t) = (u.fract(), v.fract());
        let value =
            |row: usize, column: usize| self.0[row.min(UPWARDS - 1) * AROUND + column % AROUND];
        lerp(
            lerp(value(row, column), value(row, column + 1), s),
            lerp(value(row + 1, column), value(row + 1, column + 1), s),
            t,
        )
    }

    /// Mean or maximum of the neighbors.
    fn spread(&self, merge: impl Fn([f64; 5]) -> f64) -> Self {
        let value = |row: usize, column: usize| self.0[row * AROUND + column % AROUND];
        Self(
            (0..AROUND * UPWARDS)
                .map(|index| {
                    let (row, column) = (index / AROUND, index % AROUND + AROUND);
                    merge([
                        value(row, column),
                        value(row, column - 1),
                        value(row, column + 1),
                        value(row.saturating_sub(1), column),
                        value((row + 1).min(UPWARDS - 1), column),
                    ])
                })
                .collect(),
        )
    }
}

/// Room for the hair between a hat and the head.
pub(crate) struct Cover {
    head: Globe,
    /// Middle of the edge of the hat, and the direction out of it.
    middle: Vec3,
    up: Vec3,
}

impl Cover {
    /// Thickness (m) of the hair that a hat presses down.
    const PRESSED: f64 = 0.003;

    /// Height (m) over the edge of the hat; below it, negative.
    fn above(&self, point: Vec3) -> f64 {
        crate::math::dot(sub(point, self.middle), self.up)
    }

    /// Completely hidden.
    pub fn hides(&self, point: Vec3) -> bool {
        self.above(point) > 0.012
    }

    /// Press a point of the hair under the hat.
    pub fn press(&self, point: Vec3) -> Vec3 {
        let above = self.above(point);
        if above < -0.05 {
            return point;
        }
        let from = sub(point, HEAD_CENTER);
        let radius = length(from);
        // Below the edge the hair comes out little by little.
        let room = Self::PRESSED + (-above).max(0.0) * 0.7;
        let limit = self.head.at(from) + room;
        if radius <= limit {
            return point;
        }
        add(HEAD_CENTER, scale(from, limit / radius))
    }
}

impl Hat {
    /// Hat number `kind` (from 1) with a color picked by `random`.
    pub(crate) fn wear(
        wearer: &Wearer,
        kind: usize,
        random: u32,
        kit: [Vec3; 2],
        hairy: bool,
    ) -> (Self, Cover) {
        let style = &STYLES[(kind - 1).min(STYLES.len() - 1)];
        let shape = &shapes().hats[style.shape];
        let [half_width, half_depth, height, ..] = shape.numbers;
        let skin = wearer.skin_points();

        // Edge of the hat: from the forehead to just over the ears.
        let brow =
            (wearer.landmarks[17..27].iter()).fold(f64::NEG_INFINITY, |top, p| top.max(p[1]));
        let front_y = brow + style.over[0];
        let front_z = (skin.iter())
            .filter(|p| p[0].abs() < 0.01 && (p[1] - front_y).abs() < 0.005)
            .fold(0.0, |front: f64, p| front.max(p[2]));
        let [right, left] = wearer.ear_tops;
        let ear = lerp3(right, left, 0.5);
        let ear_y = right[1].max(left[1]) + style.over[1];
        let slope = ((front_y - ear_y) / (front_z - ear[2])).clamp(-0.1, 0.45);
        let up = normalize_or([0.0, 1.0, -slope], [0.0, 1.0, 0.0]);
        let ahead = [0.0, -up[2], up[1]];
        let origin = [0.0, front_y, front_z];
        let (mut wide_x, mut near, mut far) = (0.0f64, 0.0f64, 0.0f64);
        for &p in &skin {
            let from = sub(p, origin);
            if crate::math::dot(from, up).abs() < 0.005 {
                let along = crate::math::dot(from, ahead);
                wide_x = wide_x.max(p[0].abs());
                near = near.max(along);
                far = far.min(along);
            }
        }
        let room = if hairy { 0.005 } else { 0.0025 };
        let middle = add(origin, scale(ahead, (near + far) / 2.0));
        let sizes = [
            (wide_x + room) / half_width,
            ((near - far) / 2.0 + room) / half_depth,
        ];
        let tall = (sizes[0] + sizes[1]) / 2.0;
        let turn = if style.back { -1.0 } else { 1.0 };
        let to_head = |[x, y, z]: Vec3| {
            add(
                add([x * turn, 0.0, 0.0], scale(up, y)),
                scale(ahead, z * turn),
            )
        };
        let mut positions: Vec<Vec3> = (shape.positions.iter())
            .map(|&[x, y, z]| add(middle, to_head([x * sizes[0], y * tall, z * sizes[1]])))
            .collect();

        // Radius of the head, and of the inside of the hat, in all directions.
        let mut head = Globe(vec![0.0; AROUND * UPWARDS]);
        for &p in &skin {
            let from = sub(p, HEAD_CENTER);
            let radius = &mut head.0[Globe::cell(from)];
            *radius = radius.max(length(from));
        }
        let head = head.spread(|values| {
            if values[0] > 0.0 {
                values[0]
            } else {
                values.into_iter().fold(0.0, f64::max)
            }
        });
        let mut push = Globe(vec![0.0; AROUND * UPWARDS]);
        for (&p, shape) in positions.iter().zip(&shape.positions) {
            // The brim is not on the head.
            let flat = (shape[0] / half_width).hypot(shape[2] / half_depth);
            if shape[1] < -0.004 || flat > 1.12 {
                continue;
            }
            let from = sub(p, HEAD_CENTER);
            let factor = &mut push.0[Globe::cell(from)];
            *factor = factor.max((head.at(from) + room) / length(from));
        }
        let largest = |values: [f64; 5]| values.into_iter().fold(0.0, f64::max);
        let mean = |values: [f64; 5]| {
            let known = values.into_iter().filter(|&value| value > 0.0);
            let (sum, count) = known.fold((0.0, 0.0), |(s, n), value| (s + value, n + 1.0));
            if count > 0.0 { sum / count } else { 0.0 }
        };
        let push = push.spread(largest).spread(mean).spread(mean).spread(mean);
        for (p, shape) in positions.iter_mut().zip(&shape.positions) {
            let from = sub(*p, HEAD_CENTER);
            let needed = push.at(from);
            if needed <= 0.0 {
                continue;
            }
            // Loose at the top.
            let snug = style.snug * (1.0 - 0.6 * smoothstep(0.3, 0.9, shape[1] / height));
            let factor = lerp(needed.max(1.0), needed, snug);
            *p = add(HEAD_CENTER, scale(from, factor));
        }

        let mut mesh = Mesh::default();
        for (vertex, &position) in positions.iter().enumerate() {
            let [x, y, z] = shape.normals[vertex];
            let normal = to_head([x / sizes[0], y / tall, z / sizes[1]]);
            mesh.push(position, normalize_or(normal, up), shape.uvs[vertex]);
            mesh.surface
                .push([shape.materials[vertex].into(), 0.0, 0.0, 0.0]);
        }
        mesh.indices.clone_from(&shape.indices);
        let pick = random as usize % (CLOTHS.len() + 2);
        // Caps and knitted hats also come in the colors of the team.
        let color = match pick.checked_sub(CLOTHS.len()) {
            Some(index) if style.shape < 2 => kit[index].map(|value| value * 0.8 + 0.004),
            _ => CLOTHS[pick % CLOTHS.len()],
        };
        let hat = Self {
            mesh,
            color,
            ribbon: style.ribbon,
            cloth: style.shape,
        };
        (hat, Cover { head, middle, up })
    }
}

/// Press the points of the solid hair under a hat.
pub(crate) fn press_all(cover: &Cover, points: &mut [[f32; 3]]) {
    for point in points {
        *point = narrow(cover.press(wide(*point)));
    }
}
