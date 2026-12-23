//! Boots and sneakers: rings around the foot, like on a last, that turn from
//! the opening at the ankle over the heel towards the toes.

use crate::math::{Vec3, add, dot, length, scale, smoothstep, sub};

/// Vertices of a ring.
const AROUND: usize = 48;
/// Rings from the opening to under the ankle, and from there to the toes.
const TURNING: usize = 16;
const AHEAD: usize = 34;

/// What a shoe is like. Lengths in meters.
#[derive(Clone, Copy)]
pub struct Last {
    /// Height of the opening over the ground.
    pub opening: f64,
    /// Thickness under the foot and around it.
    pub sole: f64,
    pub upper: f64,
    /// How far the edge of the sole stands out.
    pub edge: f64,
}

pub struct Shoe {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// From heel (0) to toe (1), and height over the ground.
    pub places: Vec<[f64; 2]>,
    /// Way to the side from the middle of the foot.
    pub sides: Vec<f64>,
}

/// Convex outline of points, counterclockwise.
fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut line: Vec<[f64; 2]> = Vec::new();
        for point in points {
            while line.len() > 1 && turn(line[line.len() - 2], line[line.len() - 1], point) <= 0.0 {
                line.pop();
            }
            line.push(point);
        }
        line.pop();
        line
    };
    let mut outline = half(&mut points.iter().copied());
    outline.extend(half(&mut points.iter().rev().copied()));
    outline
}

/// Distance from the origin to the outline in some direction.
fn reach(outline: &[[f64; 2]], direction: [f64; 2]) -> f64 {
    let mut far = 0.0f64;
    for (k, &a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        let edge = [b[0] - a[0], b[1] - a[1]];
        let across = direction[0] * edge[1] - direction[1] * edge[0];
        if across.abs() < 1e-12 {
            continue;
        }
        let way = (a[0] * edge[1] - a[1] * edge[0]) / across;
        let along = (a[0] * direction[1] - a[1] * direction[0]) / across;
        if way > far && (-1e-9..=1.0 + 1e-9).contains(&along) {
            far = way;
        }
    }
    far
}

impl Shoe {
    /// `foot` are points of the bare foot, `ahead` the way the toes point.
    pub fn over(foot: &[Vec3], ankle: Vec3, ahead: Vec3, ground: f64, last: Last) -> Self {
        let ahead = scale([ahead[0], 0.0, ahead[2]], 1.0 / ahead[0].hypot(ahead[2]));
        let side = [ahead[2], 0.0, -ahead[0]];
        // Coordinates of the foot: side, height, length.
        let mut local: Vec<Vec3> = foot
            .iter()
            .map(|&point| {
                let way = sub(point, ankle);
                [dot(way, side), point[1] - ground, dot(way, ahead)]
            })
            .collect();
        let end = |sign: f64| local.iter().map(|p| p[2] * sign).fold(f64::MIN, f64::max) * sign;
        let (heel, toe) = (end(-1.0), end(1.0));
        // Some bodies do not stand level: heel and toes go down to the ground.
        let share = |p: &Vec3| (p[2] - heel) / (toe - heel);
        let lowest = |from: f64, to: f64| {
            let part = local.iter().filter(|p| (from..=to).contains(&share(p)));
            part.map(|p| p[1]).fold(f64::INFINITY, f64::min)
        };
        let (back, front) = (lowest(0.0, 0.3), lowest(0.7, 1.0));
        for point in &mut local {
            let on = ((share(point) - 0.15) / 0.65).clamp(0.0, 1.0);
            // The ankle stays where the sock is.
            let low = smoothstep(0.075, 0.025, point[1]);
            point[1] -= (back + (front - back) * on) * low;
        }
        // The rings turn around the instep, in front of the opening.
        let front = local
            .iter()
            .filter(|p| (p[1] - last.opening).abs() < 0.012)
            .map(|p| p[2])
            .fold(0.0, f64::max);
        let pivot = [last.opening, front];
        let count = TURNING + AHEAD;
        let mut middles = Vec::with_capacity(count);
        let mut reaches = vec![[0.0f64; AROUND]; count];
        // Every ring lies in a plane: its direction away from the pivot, and
        // the pivot moved on.
        let plane = |ring: usize| {
            if ring < TURNING {
                let turn = ring as f64 / TURNING as f64 * std::f64::consts::FRAC_PI_2;
                (pivot, [-turn.sin(), -turn.cos()])
            } else {
                let on = (ring - TURNING) as f64 / (AHEAD - 1) as f64;
                // Closer together where the toes round off.
                let on = 1.0 - (1.0 - on).powf(1.35);
                ([pivot[0], front + (toe - 0.0015 - front) * on], [-1.0, 0.0])
            }
        };
        for (ring, reaches) in reaches.iter_mut().enumerate() {
            let (from, down) = plane(ring);
            let across = [down[1], -down[0]];
            let cut: Vec<[f64; 2]> = local
                .iter()
                .filter_map(|p| {
                    let way = [p[1] - from[0], p[2] - from[1]];
                    let off = way[0] * across[0] + way[1] * across[1];
                    let on = way[0] * down[0] + way[1] * down[1];
                    // Nothing further ahead is wider: one cap over all toes.
                    let capped = ring >= TURNING && way[1] > 0.0;
                    ((off.abs() < 0.007 || capped) && on > -0.02).then_some([p[0], on])
                })
                .collect();
            let ends = |k: usize| {
                let values = cut.iter().map(|p| p[k]);
                let low = values.clone().fold(f64::MAX, f64::min);
                (low + values.fold(f64::MIN, f64::max)) / 2.0
            };
            let middle = if cut.len() < 3 {
                [0.0, 0.0]
            } else {
                [ends(0), ends(1)]
            };
            middles.push(middle);
            let outline = hull(
                cut.iter()
                    .map(|p| [p[0] - middle[0], p[1] - middle[1]])
                    .collect(),
            );
            for (k, reached) in reaches.iter_mut().enumerate() {
                let turn = k as f64 / AROUND as f64 * std::f64::consts::TAU;
                *reached = reach(&outline, [turn.sin(), turn.cos()]);
            }
        }
        // No steps from ring to ring.
        for _ in 0..8 {
            let own = reaches.clone();
            let centers = middles.clone();
            for ring in 1..count - 1 {
                for k in 0..AROUND {
                    let beside = own[ring - 1][k] + own[ring + 1][k];
                    reaches[ring][k] = own[ring][k] * 0.5 + beside * 0.25;
                }
                middles[ring] = [0, 1].map(|n| {
                    centers[ring][n] * 0.5 + (centers[ring - 1][n] + centers[ring + 1][n]) * 0.25
                });
            }
        }

        let mut shoe = Self {
            points: Vec::new(),
            triangles: Vec::new(),
            places: Vec::new(),
            sides: Vec::new(),
        };
        let mut push = |side_way: f64, height: f64, way: f64| {
            // Flat below.
            let height = height + (-last.sole - height) * smoothstep(0.010, 0.002, height);
            let point = add(ankle, add(scale(side, side_way), scale(ahead, way)));
            shoe.points.push([point[0], ground + height, point[2]]);
            let along = (way - heel) / (toe - heel);
            shoe.places.push([along, height + last.sole]);
            shoe.sides.push(side_way);
        };
        for ring in 0..count {
            let (from, down) = plane(ring);
            let [middle, below] = middles[ring];
            // The last rings close the tip.
            let left = (count - 1 - ring) as f64;
            let out = last.upper
                * (1.0 - 0.6 * smoothstep(3.0, 0.0, left))
                * smoothstep(-2.0, 4.0, ring as f64);
            for (k, &far) in reaches[ring].iter().enumerate() {
                let (sin, cos) = (k as f64 / AROUND as f64 * std::f64::consts::TAU).sin_cos();
                let height = from[0] + down[0] * (below + (far + out) * cos);
                let wide = out + last.edge * smoothstep(0.026, 0.010, height);
                let on = below + (far + wide) * cos;
                push(
                    middle + (far + wide) * sin,
                    from[0] + down[0] * on,
                    from[1] + down[1] * on,
                );
            }
        }
        let tip = plane(count - 1);
        let [middle, below] = middles[count - 1];
        push(middle, tip.0[0] - below, tip.0[1] + last.upper * 0.8);
        let vertex = |ring: usize, k: usize| (ring * AROUND + k % AROUND) as u32;
        for ring in 0..count - 1 {
            for k in 0..AROUND {
                let [a, b] = [vertex(ring, k), vertex(ring, k + 1)];
                let [c, d] = [vertex(ring + 1, k), vertex(ring + 1, k + 1)];
                shoe.triangles.extend([[a, b, c], [b, d, c]]);
            }
        }
        let tip = (count * AROUND) as u32;
        for k in 0..AROUND {
            shoe.triangles
                .push([vertex(count - 1, k), vertex(count - 1, k + 1), tip]);
        }
        // Out is where the sides are, whatever foot it is.
        let [a, b, c] = shoe.triangles[AROUND].map(|v| shoe.points[v as usize]);
        let (u, v) = (sub(b, a), sub(c, a));
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let ring = (0..AROUND).fold([0.0; 3], |sum, k| add(sum, shoe.points[AROUND + k]));
        if dot(normal, sub(a, scale(ring, 1.0 / AROUND as f64))) < 0.0 {
            for triangle in &mut shoe.triangles {
                triangle.swap(1, 2);
            }
        }
        shoe
    }
}

/// The transform of the points next to a place.
pub fn nearest(points: &[Vec3], place: Vec3, count: usize) -> Vec<(usize, f64)> {
    let mut order: Vec<(f64, usize)> = points
        .iter()
        .enumerate()
        .map(|(v, &point)| (length(sub(point, place)), v))
        .collect();
    let count = count.min(order.len());
    order.select_nth_unstable_by(count - 1, |a, b| a.0.total_cmp(&b.0));
    order[..count]
        .iter()
        .map(|&(_, v)| (v, 1.0 / count as f64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outlines_reach_their_corners() {
        let square = hull(vec![
            [-1.0, -1.0],
            [1.0, -1.0],
            [0.2, 0.1],
            [1.0, 1.0],
            [-1.0, 1.0],
        ]);
        assert_eq!(square.len(), 4);
        assert!((reach(&square, [1.0, 0.0]) - 1.0).abs() < 1e-9);
        assert!((reach(&square, [0.6, 0.8]) - 1.25).abs() < 1e-9);
    }
}
