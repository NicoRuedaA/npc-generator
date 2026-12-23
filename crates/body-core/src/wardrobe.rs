//! What players wear. Every garment is cut out of the surface of the body,
//! widened like a pattern and left to fall.

use face_core::{Mesh, Profile, Randomizer, Rgb, hash_seed, smooth_normals, srgb_to_linear};

use crate::anatomy::Anatomy;
use crate::cloth::{Cloth, Fabric, Support, part};
use crate::data::{Data, joint};
use crate::math::{Transform, Vec3, add, dot, length, lerp, scale, smoothstep, sub};
use crate::piece::{Piece, open_edges};
use crate::shoes::{Last, Shoe, nearest};

/// What a player has on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Clothes {
    /// Jersey, shorts, socks and boots in the colors of the kit.
    #[default]
    Kit,
    /// T-shirt or sweatshirt, trousers or shorts, and sneakers.
    Street,
}

impl Clothes {
    pub const ALL: [Self; 2] = [Self::Kit, Self::Street];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Kit => "kit",
            Self::Street => "street",
        }
    }
}

/// First value of the surface of a body's mesh: what it is made of. Must match
/// the `BODY` part of `face-render/shaders/mesh.frag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Skin,
    Jersey,
    Shorts,
    Sock,
    Boot,
    Cotton,
    Denim,
    Twill,
    Sneaker,
}

struct Top {
    piece: Piece,
    material: Material,
    /// Length (m) from the shoulder.
    sleeve: f64,
    /// Ends in tight cuffs and a waistband.
    cuffs: bool,
    /// Width of the pattern compared with chest and arm.
    width: [f64; 2],
    fabric: Fabric,
}

struct Bottom {
    piece: Piece,
    /// Height (m) of the end of the legs.
    hem: f64,
    /// Width of the legs compared with the thigh, at the top and at the ankle.
    width: [f64; 2],
    fabric: Fabric,
}

const BOOT: Last = Last {
    opening: 0.088,
    sole: 0.010,
    upper: 0.0055,
    edge: 0.002,
};
const SNEAKER: Last = Last {
    opening: 0.082,
    sole: 0.024,
    upper: 0.007,
    edge: 0.005,
};

/// All garments, cut once.
pub struct Wardrobe {
    jersey: Top,
    shirt: Top,
    sweater: Top,
    shorts: Bottom,
    long_shorts: Bottom,
    trousers: Bottom,
    socks: Piece,
    short_socks: Piece,
    /// Points of the feet, right and left.
    feet: [Vec<u32>; 2],
    /// Skin that shows with short and long sleeves, and between shorts and socks.
    forearms: Piece,
    hands: Piece,
    knees: Piece,
    shins: Piece,
}

/// Height (m) of the waist of shorts and trousers.
const WAISTBAND: f64 = 1.0;

impl Wardrobe {
    /// `triangles` are those of the skin of head and body.
    pub fn new(data: &Data, triangles: &[[u32; 3]]) -> Self {
        let count = data.places.len();
        let place = |v: usize| data.places[v].map(f64::from);
        let cut = |inside: &dyn Fn(f64, f64) -> f64| {
            Piece::cut(count, triangles, |v| {
                let [along, height] = place(v);
                inside(along, height)
            })
        };
        let top = |hem: f64, longer: usize, sleeve: f64| {
            let piece = cut(&|along, height| {
                (sleeve - along).min(if along > 0.0 { 1.0 } else { height - hem })
            });
            piece.lengthened(longer, 0.013, |(a, _, _)| {
                let [along, height] = place(a as usize);
                along < 0.0 && height < 1.0
            })
        };
        let bottom = |hem: f64| {
            cut(&|along, height| {
                if along > 0.0 {
                    -1.0
                } else {
                    (height - hem).min(WAISTBAND - height)
                }
            })
        };
        let leg = |low: f64, high: f64| {
            cut(&|along, height| {
                if along > 0.0 {
                    -1.0
                } else {
                    (height - low).min(high - height)
                }
            })
        };
        let light = Fabric {
            thickness: 0.004,
            stiffness: 0.12,
            steps: 300,
        };
        let heavy = Fabric {
            thickness: 0.006,
            stiffness: 0.3,
            ..light
        };
        Self {
            jersey: Top {
                piece: top(0.87, 4, 0.20),
                material: Material::Jersey,
                sleeve: 0.20,
                cuffs: false,
                width: [1.10, 1.30],
                fabric: light,
            },
            shirt: Top {
                piece: top(0.87, 3, 0.19),
                material: Material::Cotton,
                sleeve: 0.19,
                cuffs: false,
                width: [1.08, 1.26],
                fabric: Fabric {
                    stiffness: 0.18,
                    ..light
                },
            },
            sweater: Top {
                piece: top(0.87, 1, 0.49),
                material: Material::Cotton,
                sleeve: 0.49,
                cuffs: true,
                width: [1.12, 1.22],
                fabric: heavy,
            },
            shorts: Bottom {
                piece: bottom(0.56),
                hem: 0.56,
                width: [1.10, 1.16],
                fabric: light,
            },
            long_shorts: Bottom {
                piece: bottom(0.50),
                hem: 0.50,
                width: [1.06, 1.06],
                fabric: heavy,
            },
            trousers: Bottom {
                piece: bottom(0.085),
                hem: 0.085,
                width: [1.03, 0.98],
                fabric: heavy,
            },
            socks: leg(0.06, 0.43),
            short_socks: leg(0.06, 0.16),
            feet: [false, true].map(|left| {
                (data.share.len()..count)
                    .filter(|&v| {
                        let [along, height] = place(v);
                        let point = data.points[v - data.share.len() + data.active.len()];
                        along < 0.0 && height < 0.14 && (point[0] > 0.0) == left
                    })
                    .map(|v| v as u32)
                    .collect()
            }),
            forearms: cut(&|along, _| along - 0.03),
            hands: cut(&|along, _| along - 0.44),
            knees: leg(0.40, 0.66),
            shins: leg(0.12, 0.62),
        }
    }
}

/// The body that is dressed.
pub struct Wearer<'a> {
    pub data: &'a Data,
    pub anatomy: &'a Anatomy,
    /// Number in the anatomy of every point of the surface.
    pub numbers: &'a [u32],
    /// Transforms of the points of the anatomy into the pose.
    pub pose: &'a [Transform],
    /// The posed surface of head and body.
    pub points: &'a [Vec3],
    pub normals: &'a [[f32; 3]],
    /// Normals of the anatomy, standing.
    pub rest_normals: &'a [Vec3],
    /// Height (m) of a point above the collar.
    pub above_collar: &'a dyn Fn(Vec3) -> f64,
    /// Whether the cloth gets its finer folds.
    pub fine: bool,
}

/// Part of the body at a place of its surface.
fn part_of([along, height]: [f64; 2], left: bool) -> u8 {
    match (along > 0.0, height < 0.80) {
        (true, _) if left => part::LEFT_ARM,
        (true, _) => part::RIGHT_ARM,
        (_, true) if left => part::LEFT_LEG,
        (_, true) => part::RIGHT_LEG,
        _ => part::TRUNK,
    }
}

/// One part of the mesh under construction.
struct Layer {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    places: Vec<[f64; 2]>,
    /// Shoes: way to the side from their middle (m).
    sides: Vec<f64>,
    /// Skin: how much of palm, joint and nail there is, in place of a color.
    masks: Vec<[f64; 3]>,
    color: [f64; 3],
    material: Material,
}

impl Wearer<'_> {
    fn number(&self, v: usize) -> usize {
        self.numbers[v] as usize
    }

    fn rest(&self, piece: &Piece) -> Vec<Vec3> {
        let points = &self.anatomy.points;
        let points =
            piece.sample(|a, b, t| lerp(points[self.number(a)], points[self.number(b)], t));
        let down = |(point, drop): (Vec3, &f64)| sub(point, [0.0, *drop, 0.0]);
        points.into_iter().zip(&piece.drop).map(down).collect()
    }

    fn turns(&self, piece: &Piece) -> Vec<Transform> {
        piece.sample(|a, b, t| {
            let ends = [(a, 1.0 - t), (b, t)];
            Transform::blend(ends.map(|(v, share)| (self.pose[self.number(v)], share)))
        })
    }

    fn skin(&self, piece: &Piece) -> Vec<Vec3> {
        piece.sample(|a, b, t| lerp(self.points[a], self.points[b], t))
    }

    fn normals(&self, piece: &Piece) -> Vec<Vec3> {
        piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.normals[v].map(f64::from));
            let normal = lerp(a, b, t);
            scale(normal, 1.0 / length(normal).max(1e-9))
        })
    }

    fn places(&self, piece: &Piece) -> Vec<[f64; 2]> {
        let places = piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.data.places[v].map(f64::from));
            [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
        });
        let down = |([along, height], drop): ([f64; 2], &f64)| [along, height - drop];
        places.into_iter().zip(&piece.drop).map(down).collect()
    }

    /// A pattern in the pose, on the skin under it.
    fn worn(&self, piece: &Piece, rest: &[Vec3], pattern: &[Vec3]) -> Vec<Vec3> {
        let turns = self.turns(piece);
        let mut skin = self.skin(piece).into_iter().zip(&turns).zip(&piece.drop);
        rest.iter()
            .zip(pattern)
            .map(|(&rest, &pattern)| {
                let ((skin, turn), &drop) = skin.next().expect("as many points");
                // The hanging rows are measured from the hem.
                let by = sub(sub(pattern, rest), [0.0, drop, 0.0]);
                add(skin, turn.direction(by))
            })
            .collect()
    }

    /// How the pose moves the waist, and how much the joined neck moves it on.
    fn hips(&self) -> (Transform, Vec3) {
        let waist =
            |&(_, place): &(usize, &[f32; 2])| place[0] < 0.0 && (1.0..1.06).contains(&place[1]);
        let places = self.data.places.iter().enumerate();
        let waist: Vec<usize> = places.filter(waist).map(|(v, _)| v).collect();
        let share = 1.0 / waist.len() as f64;
        let turns = waist.iter().map(|&v| (self.pose[self.number(v)], share));
        let (v, number) = (waist[0], self.number(waist[0]));
        let posed = self.pose[number].point(self.anatomy.points[number]);
        (Transform::blend(turns), sub(self.points[v], posed))
    }

    /// Bare skin.
    fn bare(&self, piece: &Piece, masks: &[[f64; 3]]) -> Layer {
        let mix = |a: [f64; 3], b: [f64; 3]| lerp(a, b, 0.5);
        let masks = piece.sample(|a, b, t| lerp(masks[self.number(a)], masks[self.number(b)], t));
        let mut layer = self.tight(piece, 0.0, [0.0; 3], Material::Skin);
        layer.masks = piece.spread(&masks, mix);
        layer
    }

    /// Palms, joints and nails of all points of the anatomy.
    fn skin_masks(&self) -> Vec<[f64; 3]> {
        let (points, joints) = (&self.anatomy.points, &self.anatomy.joints);
        let mut masks = vec![[0.0; 3]; points.len()];
        for (side, [_, elbow, wrist]) in joint::ARMS.into_iter().enumerate() {
            let first = wrist + 1;
            // Five fingers of four joints: thumb, index, middle, ring, little.
            let finger = |number: usize, step: usize| joints[first + number * 4 + step];
            let hand = joints[wrist];
            let cross = |a: Vec3, b: Vec3| {
                [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ]
            };
            let palm = cross(sub(finger(1, 0), hand), sub(finger(4, 0), hand));
            // The thumb lies on the side of the palm.
            let towards = dot(palm, sub(finger(0, 2), hand)).signum();
            let palm = scale(palm, towards / length(palm));
            for (v, place) in self.data.places.iter().enumerate() {
                let number = self.numbers[v] as usize;
                if place[0] < 0.2 || self.left(v) != (side == 1) {
                    continue;
                }
                let (point, normal) = (points[number], self.rest_normals[number]);
                let facing = dot(normal, palm);
                let past = dot(sub(point, hand), sub(finger(2, 0), hand))
                    / length(sub(finger(2, 0), hand));
                let inside = smoothstep(0.0, 0.5, facing) * smoothstep(-0.01, 0.02, past);
                let mut joint = smoothstep(0.045, 0.015, length(sub(point, joints[elbow])))
                    * smoothstep(0.0, -0.6, normal[2]);
                let mut nail = 0.0f64;
                for number in 0..5 {
                    for step in 0..3 {
                        let near = length(sub(point, finger(number, step)));
                        let knuckle =
                            smoothstep(0.016, 0.007, near) * smoothstep(0.0, -0.5, facing);
                        joint =
                            joint.max(knuckle * if step == 0 && number == 0 { 0.0 } else { 0.8 });
                    }
                    let (from, to) = (finger(number, 2), finger(number, 3));
                    let way = sub(to, from);
                    let t = dot(sub(point, from), way) / dot(way, way);
                    let off = sub(point, lerp(from, to, t));
                    // The back of a finger; that of the thumb looks sideways.
                    let back = if number == 0 {
                        let flat = cross(way, cross(palm, way));
                        scale(flat, -1.0 / length(flat).max(1e-9))
                    } else {
                        scale(palm, -1.0)
                    };
                    let wide = length(sub(off, scale(back, dot(off, back))));
                    nail = nail.max(
                        smoothstep(0.42, 0.55, t)
                            * smoothstep(1.25, 1.05, t)
                            * smoothstep(0.0075, 0.0055, wide)
                            * smoothstep(0.35, 0.65, dot(normal, back)),
                    );
                }
                masks[number] = [inside, joint.min(1.0) * (1.0 - nail), nail];
            }
        }
        // Knees.
        for [_, knee, _] in joint::LEGS {
            for (number, &point) in points.iter().enumerate() {
                let near = smoothstep(0.075, 0.03, length(sub(point, joints[knee])) - 0.02);
                let ahead = smoothstep(0.2, 0.8, self.rest_normals[number][2]);
                let mask = &mut masks[number][1];
                *mask = mask.max(near * ahead * 0.7);
            }
        }
        masks
    }

    /// Tight clothes and skin: a fixed distance from the body.
    fn tight(&self, piece: &Piece, thickness: f64, color: [f64; 3], material: Material) -> Layer {
        let normals = self.normals(piece);
        let out = |(point, &normal): (Vec3, &Vec3)| add(point, scale(normal, thickness));
        let points: Vec<Vec3> = self
            .skin(piece)
            .into_iter()
            .zip(&normals)
            .map(out)
            .collect();
        self.layer(piece, points, color, material)
    }

    fn layer(
        &self,
        piece: &Piece,
        points: Vec<Vec3>,
        color: [f64; 3],
        material: Material,
    ) -> Layer {
        Layer {
            points: piece.refined(&points),
            triangles: piece.fine.clone(),
            places: self.finer_places(piece),
            sides: Vec::new(),
            masks: Vec::new(),
            color,
            material,
        }
    }

    fn finer_places(&self, piece: &Piece) -> Vec<[f64; 2]> {
        // Like the points, so that lines on the cloth stay straight.
        let places = self.places(piece);
        let places: Vec<Vec3> = places.iter().map(|&[a, b]| [a, b, 0.0]).collect();
        let finer = piece.refined(&places);
        finer.into_iter().map(|[a, b, _]| [a, b]).collect()
    }

    /// Whether a place on the standing body is on its left.
    fn left(&self, v: usize) -> bool {
        // Points of the head have no arms and legs to tell apart.
        let number = self.numbers[v] as usize;
        self.data
            .points
            .get(number)
            .is_some_and(|point| point[0] > 0.0)
    }

    /// The bare body.
    fn support(&self, on: impl Fn([f64; 2]) -> bool) -> Support {
        let mut support = Support::default();
        for (v, place) in self.data.places.iter().enumerate() {
            let place = place.map(f64::from);
            if on(place) {
                let normal = self.normals[v].map(f64::from);
                support.add(self.points[v], normal, part_of(place, self.left(v)));
            }
        }
        support
    }

    /// Parts that a garment can touch.
    fn touches(&self, piece: &Piece, places: &[[f64; 2]]) -> Vec<u8> {
        let sources = piece.source.iter().zip(places);
        sources
            .map(|(&(v, _, _), &[along, height])| {
                let left = self.left(v as usize);
                let arm = part_of([1.0, height], left);
                let leg = part_of([-1.0, 0.0], left);
                match (along, height) {
                    (0.07.., _) => arm,
                    (0.0.., _) => arm | part::TRUNK,
                    (_, ..0.74) => leg,
                    (_, ..0.80) => leg | part::TRUNK,
                    _ => part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG,
                }
            })
            .collect()
    }

    /// Let a garment fall in its coarse mesh and then in the finer one.
    fn fall(
        &self,
        piece: &Piece,
        pattern: &[Vec3],
        start: Vec<Vec3>,
        free: Vec<f64>,
        support: &Support,
        fabric: Fabric,
    ) -> Vec<Vec3> {
        let touches = if (self.places(piece).iter()).any(|place| place[0] > 0.07) {
            // Shirts hang over both legs.
            let mut places = self.places(piece);
            for place in &mut places {
                place[1] = place[1].max(0.9);
            }
            self.touches(piece, &places)
        } else {
            self.touches(piece, &self.places(piece))
        };
        let normals = smooth_normals(&start, &piece.triangles);
        let mut cloth = Cloth::new(
            &piece.triangles,
            pattern,
            start,
            free.clone(),
            touches.clone(),
        );
        cloth.take_out(&normals, support, fabric.thickness);
        cloth.settle(support, fabric);
        let refined = piece.refined(&cloth.points);
        if !self.fine {
            return refined;
        }
        let free = piece.spread(&free, |a, b| if a * b > 0.0 { 1.0 } else { 0.0 });
        let touches = piece.spread(&touches, |a, b| a | b);
        let mut cloth = Cloth::new(&piece.fine, &piece.refined(pattern), refined, free, touches);
        let fabric = Fabric {
            steps: 72,
            ..fabric
        };
        cloth.settle(support, fabric);
        cloth.points
    }

    fn bottom(
        &self,
        bottom: &Bottom,
        support: &Support,
        color: [f64; 3],
        material: Material,
    ) -> Layer {
        let piece = &bottom.piece;
        let (rest, places) = (self.rest(piece), self.places(piece));
        let joints = &self.anatomy.joints;
        // How wide the thigh is, under the hips.
        let radius = |point: Vec3, side: usize| {
            let [hip, knee, ankle] = joint::LEGS[side].map(|k| joints[k]);
            let (from, to) = if point[1] > knee[1] {
                (hip, knee)
            } else {
                (knee, ankle)
            };
            let t = ((point[1] - from[1]) / (to[1] - from[1])).min(1.0);
            let axis = lerp(from, to, t);
            let out = [point[0] - axis[0], 0.0, point[2] - axis[2]];
            (axis, out, length(out))
        };
        let side = |point: Vec3| usize::from(point[0] > 0.0);
        let thigh: Vec<f64> = rest
            .iter()
            .zip(&places)
            .filter(|(_, place)| (0.68..0.74).contains(&place[1]))
            .map(|(&point, _)| radius(point, side(point)).2)
            .collect();
        let thigh = thigh.iter().sum::<f64>() / thigh.len().max(1) as f64;
        let normals = piece.sample(|a, b, t| {
            let [a, b] = [a, b].map(|v| self.rest_normals[self.number(v)]);
            lerp(a, b, t)
        });
        let pattern: Vec<Vec3> = rest
            .iter()
            .zip(&places)
            .enumerate()
            .map(|(v, (&point, &[_, height]))| {
                let normal = normals[v];
                let eased = add(point, scale(normal, 0.008 * smoothstep(1.0, 0.95, height)));
                let (axis, out, own) = radius(point, side(point));
                let down = smoothstep(0.80, 0.70, height);
                let width = bottom.width[0]
                    + (bottom.width[1] - bottom.width[0])
                        * ((0.75 - height) / 0.70).clamp(0.0, 1.0);
                // Trousers get narrower below the knee.
                let narrow = 1.0 - 0.32 * smoothstep(0.55, 0.12, height);
                let wide = (own + 0.008).max(thigh * width * narrow);
                let straight = [
                    axis[0] + out[0] / own.max(1e-6) * wide,
                    // A little too long, so that it folds.
                    point[1],
                    axis[2] + out[2] / own.max(1e-6) * wide,
                ];
                lerp(eased, straight, down)
            })
            .collect();
        let start = self.worn(piece, &rest, &pattern);
        let free = places
            .iter()
            .map(|place| {
                if place[1] > WAISTBAND - 0.025 {
                    0.0
                } else {
                    1.0
                }
            })
            .collect();
        let points = self.fall(piece, &pattern, start, free, support, bottom.fabric);
        Layer {
            sides: vec![bottom.hem; points.len()],
            points,
            triangles: piece.fine.clone(),
            places: self.finer_places(piece),
            masks: Vec::new(),
            color,
            material,
        }
    }

    fn top(&self, top: &Top, support: &Support, color: [f64; 3]) -> Layer {
        const BINS: usize = 36;
        let piece = &top.piece;
        let (rest, places) = (self.rest(piece), self.places(piece));
        let joints = &self.anatomy.joints;
        let spine = joint::SPINE.map(|k| joints[k]);
        // Middle of the trunk at some height.
        let middle = |height: f64| {
            let above = spine.iter().position(|p| p[1] > height).unwrap_or(3).max(1);
            let (low, high) = (spine[above - 1], spine[above]);
            lerp(
                low,
                high,
                ((height - low[1]) / (high[1] - low[1])).clamp(0.0, 1.0),
            )[2]
        };
        let around = |point: Vec3| {
            let out = [point[0], 0.0, point[2] - middle(point[1])];
            let turn = (out[0].atan2(out[2]) / std::f64::consts::TAU).rem_euclid(1.0);
            (out, length(out), turn * BINS as f64)
        };
        // Outline of the chest, seen from above.
        let mut chest = [0.0f64; BINS];
        for (&point, &[along, height]) in rest.iter().zip(&places) {
            if along < 0.0 && (1.16..1.27).contains(&height) {
                let (_, radius, bin) = around(point);
                let bin = bin as usize % BINS;
                chest[bin] = chest[bin].max(radius);
            }
        }
        for _ in 0..2 {
            let own = chest;
            for (k, value) in chest.iter_mut().enumerate() {
                let sides = own[(k + 1) % BINS] + own[(k + BINS - 1) % BINS];
                *value = (own[k] * 2.0 + sides) / 4.0;
            }
        }
        // Place along the arm, and way out from its middle.
        let arm = |point: Vec3| {
            let [shoulder, elbow, wrist] =
                joint::ARMS[usize::from(point[0] > 0.0)].map(|k| joints[k]);
            let onto = |from: Vec3, to: Vec3| {
                let way = sub(to, from);
                let t = dot(sub(point, from), way) / dot(way, way);
                lerp(from, to, t)
            };
            let (upper, lower) = (onto(shoulder, elbow), onto(elbow, wrist));
            // The nearer half of the arm.
            let past = dot(sub(point, elbow), sub(elbow, shoulder)) > 0.0;
            let axis = if past { lower } else { upper };
            let out = sub(point, axis);
            (axis, out, length(out))
        };
        let biceps: Vec<f64> = rest
            .iter()
            .zip(&places)
            .filter(|(_, place)| (0.11..0.16).contains(&place[0]))
            .map(|(&point, _)| arm(point).2)
            .collect();
        let biceps = biceps.iter().sum::<f64>() / biceps.len().max(1) as f64;
        let pattern: Vec<Vec3> = rest
            .iter()
            .zip(&places)
            .map(|(&point, &[along, height])| {
                let (out, own, bin) = around(point);
                let (first, t) = (bin as usize % BINS, bin.fract());
                let outline = chest[first] + (chest[(first + 1) % BINS] - chest[first]) * t;
                let below = smoothstep(1.24, 1.02, height);
                let mut wide = (own + 0.012).max(outline * top.width[0]);
                if top.cuffs {
                    // Gathered at the hips.
                    let band = smoothstep(0.92, 0.87, height);
                    wide += (own + 0.012 - wide) * band;
                }
                let wide =
                    own + 0.006 * smoothstep(1.46, 1.32, height) + (wide - own - 0.006) * below;
                let trunk = [
                    out[0] / own.max(1e-6) * wide,
                    point[1],
                    out[2] / own.max(1e-6) * wide + point[2] - out[2],
                ];
                let (axis, out, own) = arm(point);
                let end = if top.cuffs {
                    smoothstep(0.44, 0.47, along)
                } else {
                    0.0
                };
                let taper = 1.0
                    - if top.cuffs {
                        0.25 * smoothstep(0.2, 0.45, along)
                    } else {
                        0.0
                    };
                let wide = (own + 0.008).max(biceps * top.width[1] * taper);
                let wide = wide + (own + 0.004 - wide) * end;
                let sleeve = add(axis, scale(out, wide / own.max(1e-6)));
                lerp(trunk, sleeve, smoothstep(0.02, 0.10, along))
            })
            .collect();
        let mut start = self.worn(piece, &rest, &pattern);
        // The hem hangs from the hips; it does not follow the thighs.
        let (hips, shift) = self.hips();
        for (v, start) in start.iter_mut().enumerate() {
            let [along, height] = places[v];
            if along < 0.0 {
                let hanging = sub(pattern[v], [0.0, piece.drop[v], 0.0]);
                let hanging = add(hips.point(hanging), shift);
                *start = lerp(*start, hanging, smoothstep(1.04, 0.96, height));
            }
        }
        let skin = self.skin(piece);
        let normals = self.normals(piece);
        let free: Vec<f64> = (0..start.len())
            .map(|v| {
                let [along, _] = places[v];
                if (self.above_collar)(skin[v]) > -0.024 && along < 0.0 {
                    start[v] = add(skin[v], scale(normals[v], 0.003));
                    0.0
                } else if top.cuffs && along > top.sleeve - 0.03 {
                    0.0
                } else {
                    1.0
                }
            })
            .collect();
        let points = self.fall(piece, &pattern, start, free, support, top.fabric);
        Layer {
            sides: vec![top.sleeve; points.len()],
            points,
            triangles: piece.fine.clone(),
            places: self.finer_places(piece),
            masks: Vec::new(),
            color,
            material: top.material,
        }
    }

    /// Boots and sneakers, made on the standing foot and then turned with it.
    fn shoes(&self, wardrobe: &Wardrobe, last: Last, color: [f64; 3], material: Material) -> Layer {
        let size = self.anatomy.size;
        let last = Last {
            opening: last.opening * size,
            ..last
        };
        let points = &self.anatomy.points;
        let ground = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let mut layer = Layer {
            points: Vec::new(),
            triangles: Vec::new(),
            places: Vec::new(),
            sides: Vec::new(),
            masks: Vec::new(),
            color,
            material,
        };
        for (side, feet) in wardrobe.feet.iter().enumerate() {
            let numbers: Vec<usize> = feet.iter().map(|&v| self.number(v as usize)).collect();
            let foot: Vec<Vec3> = numbers.iter().map(|&k| points[k]).collect();
            let [_, _, ankle] = joint::LEGS[side].map(|k| self.anatomy.joints[k]);
            let toes = self.anatomy.joints[joint::TOES[side]];
            let shoe = Shoe::over(&foot, ankle, sub(toes, ankle), ground, last);
            // The joined neck moves the whole body.
            let posed = self.pose[numbers[0]].point(foot[0]);
            let shift = sub(self.points[feet[0] as usize], posed);
            let first = layer.points.len() as u32;
            for &point in &shoe.points {
                let around = nearest(&foot, point, 24);
                let turn = around.into_iter();
                let turn = Transform::blend(turn.map(|(k, share)| (self.pose[numbers[k]], share)));
                layer.points.push(add(turn.point(point), shift));
            }
            let triangles = shoe.triangles.iter();
            layer
                .triangles
                .extend(triangles.map(|t| t.map(|v| v + first)));
            layer.places.extend(shoe.places);
            layer.sides.extend(shoe.sides);
        }
        layer
    }

    /// Everything the player has on and the skin that shows.
    pub fn dress(&self, wardrobe: &Wardrobe, profile: &Profile, clothes: Clothes) -> Mesh {
        let mut random = Randomizer::new(hash_seed(&format!("{}:clothes", profile.seed())));
        let kit = profile.kit();
        let mut layers = Vec::new();
        let masks = self.skin_masks();
        match clothes {
            Clothes::Kit => {
                let boots = pick(
                    &mut random,
                    &[0x16181c, 0x16181c, 0xe8eaec, 0xd8f04a, 0x2f6fe0, 0xf0562f],
                );
                layers.push(self.bare(&wardrobe.forearms, &masks));
                layers.push(self.bare(&wardrobe.knees, &masks));
                layers.push(self.tight(
                    &wardrobe.socks,
                    0.003,
                    linear(kit.primary),
                    Material::Sock,
                ));
                layers.push(self.shoes(wardrobe, BOOT, boots, Material::Boot));
                let support = self.support(|_| true);
                let shorts = self.bottom(
                    &wardrobe.shorts,
                    &support,
                    linear(kit.secondary),
                    Material::Shorts,
                );
                let support = self.over(&wardrobe.shorts, &shorts);
                layers.push(shorts);
                layers.push(self.top(&wardrobe.jersey, &support, linear(kit.primary)));
            }
            Clothes::Street => {
                let warm = random.chance(0.5);
                let long = warm || random.chance(0.65);
                let shirt = pick(
                    &mut random,
                    &[
                        0xe9e7e1, 0x23262b, 0x5a6470, 0x7a2f2b, 0x33475f, 0x4d5b41, 0xb9a58a,
                        0x9aa3ab,
                    ],
                );
                let (cloth, legs) = if long && random.chance(0.6) {
                    (
                        Material::Denim,
                        pick(&mut random, &[0x2f4159, 0x4a617d, 0x20252d]),
                    )
                } else {
                    (
                        Material::Twill,
                        pick(&mut random, &[0x8c7a5e, 0x33363b, 0x4b5040, 0x2a3040]),
                    )
                };
                let shoes = pick(
                    &mut random,
                    &[0xe6e5e1, 0xe6e5e1, 0x24262a, 0x6b6f75, 0x7b4a35],
                );
                let shoes = self.shoes(wardrobe, SNEAKER, shoes, Material::Sneaker);
                // Trousers fall over the shoes.
                let mut support = self.support(|_| true);
                let around = smooth_normals(&shoes.points, &shoes.triangles);
                for (&point, normal) in shoes.points.iter().zip(around) {
                    let both = part::LEFT_LEG | part::RIGHT_LEG;
                    support.add(point, normal.map(f64::from), both);
                }
                layers.push(shoes);
                let sock = linear(Rgb(0xdedcd6));
                layers.push(self.tight(&wardrobe.short_socks, 0.003, sock, Material::Sock));
                let bottom = if long {
                    &wardrobe.trousers
                } else {
                    &wardrobe.long_shorts
                };
                if !long {
                    layers.push(self.bare(&wardrobe.shins, &masks));
                }
                let trousers = self.bottom(bottom, &support, legs, cloth);
                let support = self.over(bottom, &trousers);
                layers.push(trousers);
                let (top, arms) = if warm {
                    (&wardrobe.sweater, &wardrobe.hands)
                } else {
                    (&wardrobe.shirt, &wardrobe.forearms)
                };
                layers.push(self.bare(arms, &masks));
                layers.push(self.top(top, &support, shirt));
            }
        }
        self.join(layers)
    }

    /// The body with shorts or trousers on, to put a shirt over.
    fn over(&self, bottom: &Bottom, cloth: &Layer) -> Support {
        let mut support = self
            .support(|[along, height]| along > 0.0 || height > WAISTBAND || height < bottom.hem);
        let around = smooth_normals(&cloth.points, &cloth.triangles);
        for (&point, normal) in cloth.points.iter().zip(around) {
            support.add(point, normal.map(f64::from), part::TRUNK);
        }
        support
    }

    fn join(&self, layers: Vec<Layer>) -> Mesh {
        let mut mesh = Mesh::default();
        for mut layer in layers {
            if layer.material != Material::Skin {
                layer.roll_hems();
            }
            let first = mesh.positions.len() as u32;
            let normals = smooth_normals(&layer.points, &layer.triangles);
            let trim = match layer.material {
                Material::Jersey | Material::Cotton => {
                    let sources = layer.points.iter().zip(&layer.places);
                    let height = sources.map(|(&point, &[along, _])| {
                        // Raised arms are not part of the collar.
                        if along < 0.0 {
                            (self.above_collar)(point)
                        } else {
                            -1.0
                        }
                    });
                    below_collar(&layer.points, &layer.triangles, height.collect())
                }
                _ => vec![TRIM; layer.points.len()],
            };
            let vertices = layer.points.iter().zip(normals).zip(&layer.places);
            for (v, (((&point, normal), place), trim)) in vertices.zip(trim).enumerate() {
                let side = layer.sides.get(v).map_or(0.0, |&side| side as f32);
                mesh.positions.push(point.map(|value| value as f32));
                mesh.normals.push(normal);
                mesh.uvs.push(place.map(|value| value as f32));
                mesh.surface
                    .push([f32::from(layer.material as u8), side, trim as f32, 0.0]);
                let color = layer.masks.get(v).copied().unwrap_or(layer.color);
                mesh.colors.push(color.map(|value| value as f32));
            }
            let triangles = layer.triangles.as_flattened();
            mesh.indices.extend(triangles.iter().map(|&v| first + v));
        }
        mesh
    }
}

impl Layer {
    /// Give the edges of the cloth a thickness, and something to see inside.
    fn roll_hems(&mut self) {
        let edges = open_edges(&self.triangles);
        let normals = smooth_normals(&self.points, &self.triangles);
        let mut inwards: std::collections::BTreeMap<u32, Vec3> = std::collections::BTreeMap::new();
        for &(a, b) in &edges {
            let along = sub(self.points[b as usize], self.points[a as usize]);
            for v in [a, b] {
                let [x, y, z] = normals[v as usize].map(f64::from);
                let side = [
                    y * along[2] - z * along[1],
                    z * along[0] - x * along[2],
                    x * along[1] - y * along[0],
                ];
                let sum = inwards.entry(v).or_insert([0.0; 3]);
                *sum = add(*sum, side);
            }
        }
        let first = self.points.len() as u32;
        let number: std::collections::HashMap<u32, u32> = inwards
            .keys()
            .enumerate()
            .map(|(k, &v)| (v, k as u32))
            .collect();
        let count = inwards.len() as u32;
        // Around the edge, and back up on the inside.
        for (deep, back) in [(0.0018, -0.0012), (0.0036, 0.0008), (0.004, 0.016)] {
            for (&v, &inwards) in &inwards {
                let inwards = scale(inwards, 1.0 / length(inwards).max(1e-9));
                let normal = normals[v as usize].map(f64::from);
                let point = sub(self.points[v as usize], scale(normal, deep));
                self.points.push(add(point, scale(inwards, back)));
                self.places.push(self.places[v as usize]);
                self.sides.extend(self.sides.get(v as usize).copied());
            }
        }
        for (a, b) in edges {
            let mut row = [a, b];
            for k in 0..3 {
                let next = [a, b].map(|v| first + k * count + number[&v]);
                self.triangles.push([row[1], row[0], next[0]]);
                self.triangles.push([row[1], next[0], next[1]]);
                row = next;
            }
        }
    }
}

/// Reach (m) of the distance to the collar.
const TRIM: f64 = 0.06;

/// Distance (m) over the surface from the line where the collar ends, from the
/// height (m) of every point above it. Farther
/// than [`TRIM`] below it, and above it, the value only says so.
fn below_collar(points: &[Vec3], triangles: &[[u32; 3]], height: Vec<f64>) -> Vec<f64> {
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
    for &[a, b, c] in triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            around[from as usize].push(to);
        }
    }
    let mut result: Vec<f64> = height
        .iter()
        .map(|&height| if height > 0.0 { 0.0 } else { TRIM })
        .collect();
    let length = |a: usize, b: usize| length(sub(points[a], points[b]));
    let mut changed: Vec<usize> = Vec::new();
    for v in (0..points.len()).filter(|&v| height[v] <= 0.0) {
        for n in around[v].iter().map(|&n| n as usize) {
            if height[n] > 0.0 {
                let share = height[v] / (height[v] - height[n]);
                result[v] = result[v].min(length(v, n) * share);
            }
        }
        if result[v] < TRIM {
            changed.push(v);
        }
    }
    while let Some(v) = changed.pop() {
        for n in around[v].iter().map(|&n| n as usize) {
            let way = result[v] + length(v, n);
            if height[n] <= 0.0 && way < result[n] {
                result[n] = way;
                changed.push(n);
            }
        }
    }
    result
}

fn linear(color: Rgb) -> [f64; 3] {
    color
        .channels()
        .map(|channel| srgb_to_linear(f64::from(channel) / 255.0))
}

fn pick(random: &mut Randomizer, colors: &[u32]) -> [f64; 3] {
    linear(Rgb(colors[random.below(colors.len() as u32) as usize]))
}
