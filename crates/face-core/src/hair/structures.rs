//! Cornrows and hair buns.

use std::f64::consts::TAU;

use super::collision::{HEAD_CENTER, atan2};
use super::groom::{Braids, BunWrap};
use super::{KIND_BRAID, KIND_BUN, Stylist};
use crate::math::{
    Vec3, add, cross, length, lerp, lerp3, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::{Detail, REDUCED_FRACTION, StrandBuilder, StrandLook, Taper};
use crate::outfit::Bun;
use crate::random::hash_unit;

/// One cornrow from the forehead to the nape.
pub(super) struct BraidRow {
    /// Angle across the head.
    lambda: f64,
    /// Angles around the ear axis where the row starts and ends.
    front: f64,
    back: f64,
    tail: f64,
    period: f64,
    half_width: f64,
    phase: f64,
}

impl BraidRow {
    pub fn layout(braids: &Braids, seed: u32, salt: u32) -> Vec<Self> {
        (0..braids.rows)
            .map(|row| {
                let random = |k: u32| hash_unit(seed, row as u32, salt ^ k);
                let place = (row as f64 + 0.5) / braids.rows as f64 - 0.5;
                let lambda = place * braids.spread + (random(1) - 0.5) * 0.05;
                Self {
                    lambda,
                    front: braids.start - 0.3 * lambda.abs() + (random(2) - 0.5) * 0.06,
                    back: -2.15 + 0.35 * lambda.abs(),
                    tail: braids.tail_mm / 1000.0 * (0.8 + 0.4 * random(3)),
                    period: braids.period_mm / 1000.0 * (0.9 + 0.2 * random(4)),
                    half_width: braids.half_width_mm / 1000.0 * (0.9 + 0.2 * random(5)),
                    phase: random(6) * TAU,
                }
            })
            .collect()
    }

    /// Rows converge towards the nape.
    fn lambda_at(&self, t: f64) -> f64 {
        self.lambda * lerp(1.0, 0.72, smoothstep(0.45, 1.0, t))
    }
}

/// Distance (m) from a point to the nearest row.
pub(super) fn row_distance(rows: &[BraidRow], point: Vec3) -> f64 {
    let offset = sub(point, HEAD_CENTER);
    let [dx, dy, dz] = offset;
    let theta = atan2(dz, dy);
    let lambda = atan2(dx, (dy * dy + dz * dz).sqrt());
    let radius = length(offset);
    rows.iter()
        .map(|row| {
            let t = ((row.front - theta) / (row.front - row.back)).clamp(0.0, 1.0);
            (lambda - row.lambda_at(t)).abs() * radius
        })
        .fold(f64::INFINITY, f64::min)
}

impl Stylist<'_> {
    /// Strands coiled as flattened spirals around the bun.
    pub(super) fn wrap_bun(
        &self,
        strands: &mut StrandBuilder,
        wrap: &BunWrap,
        bun: &Bun,
        detail: Detail,
    ) {
        const POINTS: usize = 21;
        let reduced = (wrap.strands as f64 * REDUCED_FRACTION).round() as usize;
        let axis = bun.normal;
        let e1 = normalize_or([-axis[2], 0.0, axis[0]], [0.0; 3]);
        let e2 = cross(axis, e1);
        for index in 0..if detail == Detail::Reduced {
            reduced
        } else {
            wrap.strands
        } {
            let random = |k: u32| hash_unit(self.seed, index as u32, self.salt ^ k);
            let turns = wrap.turns * (0.7 + 0.6 * random(11));
            let start = random(12) * TAU;
            let layer = random(13);
            let tilt = (random(14) - 0.5) * 0.9;
            let crown = 0.25 + 0.2 * random(15);
            let points: [Vec3; POINTS] = std::array::from_fn(|p| {
                let t = p as f64 / (POINTS - 1) as f64;
                let angle = start + t * turns * TAU;
                let polar = lerp(1.35, crown, t) + tilt * (angle * 0.5).sin();
                let radius =
                    bun.radius * (0.99 + 0.12 * layer) * (1.0 + 0.04 * (angle * 3.0 + start).sin());
                let (sin, cos) = polar.sin_cos();
                let around = add(scale(e1, angle.cos() * sin), scale(e2, angle.sin() * sin));
                let mut offset = scale(add(around, scale(axis, cos * 0.9)), radius);
                offset[1] *= 0.9;
                let mut point = add(bun.center, offset);
                self.map.keep_outside(&mut point, 1.0, 0.0005);
                point
            });
            let visibility = 0.72 + 0.28 * layer;
            let look = StrandLook {
                root: bun.root,
                random: random(17),
                kind: KIND_BUN,
                half_width: self.groom.width / 1000.0 * (0.8 + 0.4 * random(16)),
                taper: Taper::Quadratic(0.3),
                shade: [visibility; 2],
            };
            strands.add(index < reduced, &points, look, None);
        }
    }

    /// Three-strand plaits along each row, hanging free below the nape.
    pub(super) fn braid(&self, strands: &mut StrandBuilder, braids: &Braids, detail: Detail) {
        const SAMPLES: usize = 96;
        let reduced = ((braids.fibers as f64 * REDUCED_FRACTION + 0.5).round() as usize).max(3);
        let fibers = if detail == Detail::Reduced {
            reduced
        } else {
            braids.fibers
        };
        for (row_index, row) in self.rows.iter().enumerate() {
            let path: Vec<(Vec3, Vec3)> = (0..SAMPLES)
                .map(|k| {
                    let t = k as f64 / (SAMPLES - 1) as f64;
                    let (theta, lambda) = (lerp(row.front, row.back, t), row.lambda_at(t));
                    let normal = [
                        lambda.sin(),
                        theta.cos() * lambda.cos(),
                        theta.sin() * lambda.cos(),
                    ];
                    let surface = self.map.radius(&self.map.lookup(normal), 1.0);
                    let radius = surface + row.half_width * 0.55;
                    (add(HEAD_CENTER, scale(normal, radius)), normal)
                })
                .collect();
            let path_length: f64 = path
                .windows(2)
                .map(|pair| length(sub(pair[1].0, pair[0].0)))
                .sum();
            let total = path_length + row.tail;
            let count = ((total / (row.period / 5.0)).ceil() as usize + 1).min(220);
            let root = self.nearest_vertex(path[0].0);

            // Center, up and tangent of the row at each point.
            let frames: Vec<(f64, Vec3, Vec3, Vec3)> = (0..count)
                .map(|p| {
                    let s = p as f64 / (count - 1) as f64 * total;
                    if s <= path_length {
                        let f = s / path_length * (SAMPLES - 1) as f64;
                        let k = (f as usize).min(SAMPLES - 2);
                        let (a, b) = (path[k].0, path[k + 1].0);
                        (s, lerp3(a, b, f - k as f64), path[k].1, sub(b, a))
                    } else {
                        let down = [0.0, -1.0, -0.12];
                        let center = add(path[SAMPLES - 1].0, scale(down, s - path_length));
                        (s, center, [0.0, 0.0, -1.0], down)
                    }
                })
                .collect();
            for bundle in 0..3 {
                for fiber in 0..fibers {
                    let index = ((row_index * 3 + bundle) * 64 + fiber) as u32;
                    let random = |k: u32| hash_unit(self.seed, index, self.salt ^ k);
                    let (sin, cos) = (random(7) * TAU).sin_cos();
                    let spread = random(8).sqrt() * row.half_width * 0.34;
                    let points: Vec<Vec3> = frames
                        .iter()
                        .map(|&(s, center, up, tangent)| {
                            let tangent = normalize_or(tangent, [0.0; 3]);
                            let side = normalize_or(cross(tangent, up), [0.0; 3]);
                            let grow = smoothstep(0.0, 0.045, s)
                                * (1.0 - 0.35 * smoothstep(path_length, total, s));
                            let weave =
                                s / row.period * TAU + row.phase + bundle as f64 * (TAU / 3.0);
                            let across = (weave.sin() * row.half_width * 0.55 + cos * spread)
                                * lerp(0.35, 1.0, grow);
                            let rise = ((2.0 * weave).sin() * row.half_width * 0.28 + sin * spread)
                                * lerp(0.3, 1.0, grow);
                            let mut point = add(center, add(scale(side, across), scale(up, rise)));
                            self.map.keep_outside(&mut point, 1.0, 0.0004);
                            point
                        })
                        .collect();
                    let look = StrandLook {
                        root,
                        random: random(10),
                        kind: KIND_BRAID,
                        half_width: self.groom.width / 1000.0 * 1.4 * (0.8 + 0.4 * random(9)),
                        taper: Taper::Blunt,
                        shade: [0.66 + 0.3 * random(11); 2],
                    };
                    strands.add(fiber < reduced, &points, look, None);
                }
            }
        }
    }

    fn nearest_vertex(&self, point: Vec3) -> u32 {
        let gap = |vertex: u32| length(sub(wide(self.head.positions[vertex as usize]), point));
        self.scalp
            .roots
            .iter()
            .step_by(7)
            .map(|root| root.corners[0])
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
            .expect("the scalp has roots")
    }
}
