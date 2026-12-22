//! A plain sports kit, drawn from the body itself: every point of the skin
//! moves out by the thickness of what is worn there.

use face_core::{Bust, Mesh, smooth_normals};

/// Distance (m) from the shoulder to the end of the sleeve.
pub const SLEEVE: f64 = 0.15;
/// Heights over the ground (m): end of the jersey, of the shorts, of the socks
/// and of the boots.
pub const WAIST: f64 = 0.90;
pub const HEM: f64 = 0.56;
pub const SOCK: f64 = 0.41;
pub const SOLE: f64 = 0.10;

/// Reach (m) of the distance to the collar.
const TRIM: f64 = 0.06;
/// How far (m) the clothes change from one thickness to the next.
const EDGE: f64 = 0.012;
/// Rounds in which loose cloth evens out the body under it.
const ROUNDS: usize = 24;

type Vec3 = [f64; 3];

/// Distance (m) between skin and cloth, and how loose it hangs (0 to 1).
fn layer([along, height]: [f32; 2], under_collar: f64) -> (f64, f64) {
    let (along, height) = (f64::from(along), f64::from(height));
    // 1 before the end of a piece, 0 after it.
    let before = |end: f64, value: f64| 1.0 - smoothstep(end - EDGE, end, value);
    let from = |start: f64| 1.0 - before(start, height);
    let body = before(SLEEVE, along);
    let jersey = from(WAIST) * body;
    // Shorts go on under the jersey.
    let shorts = from(HEM) * (1.0 - from(WAIST)) * before(0.05, along);
    let sock = before(SOCK, height);
    let boot = before(SOLE, height);
    let collar = smoothstep(0.0, 0.05, under_collar);
    let thickness = jersey * (0.003 + 0.008 * collar)
        + shorts * 0.010
        + sock * (1.0 - boot) * 0.002
        + boot * 0.005;
    (thickness, (jersey * collar + shorts).min(1.0))
}

fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance (m) over the surface from the line where the collar ends. Farther
/// than [`TRIM`] below it, and above it, the value only says so.
fn below_collar(points: &[Vec3], around: &[Vec<u32>], bust: &Bust) -> Vec<f64> {
    let height: Vec<f64> = points.iter().map(|&p| bust.above_collar(p)).collect();
    let mut result: Vec<f64> = height
        .iter()
        .map(|&height| if height > 0.0 { 0.0 } else { TRIM })
        .collect();
    let length = |a: usize, b: usize| -> f64 {
        let squares = (0..3).map(|k| (points[a][k] - points[b][k]).powi(2));
        squares.sum::<f64>().sqrt()
    };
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

/// Body and clothes below the collar.
pub fn dress(points: &[Vec3], triangles: &[[u32; 3]], places: &[[f32; 2]], bust: &Bust) -> Mesh {
    let normals = smooth_normals(points, triangles);
    let layers: Vec<(f64, f64)> = points
        .iter()
        .zip(places)
        .map(|(&point, &place)| layer(place, -bust.above_collar(point)))
        .collect();
    let mut cloth: Vec<Vec3> = (0..points.len())
        .map(|v| std::array::from_fn(|k| points[v][k] + f64::from(normals[v][k]) * layers[v].0))
        .collect();

    let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
    for &[a, b, c] in triangles {
        // Every edge belongs to two triangles, once in each direction.
        for (from, to) in [(a, b), (b, c), (c, a)] {
            around[from as usize].push(to);
        }
    }
    let loose: Vec<usize> = (0..points.len())
        .filter(|&v| layers[v].1 > 0.0 && !around[v].is_empty())
        .collect();
    for _ in 0..ROUNDS {
        let before = cloth.clone();
        for &v in &loose {
            let count = around[v].len() as f64;
            let mean: Vec3 = std::array::from_fn(|k| {
                around[v]
                    .iter()
                    .map(|&n| before[n as usize][k])
                    .sum::<f64>()
                    / count
            });
            let (thickness, looseness) = layers[v];
            // Only in and out: sideways the hems would lose their line.
            let normal = normals[v].map(f64::from);
            let out = |place: &Vec3| -> f64 {
                (0..3).map(|k| (place[k] - points[v][k]) * normal[k]).sum()
            };
            let own = out(&before[v]);
            let moved = own + (out(&mean) - own) * 0.6 * looseness;
            // Cloth hangs off the body but never goes into it.
            let moved = moved.max(thickness * 0.6);
            cloth[v] = std::array::from_fn(|k| points[v][k] + normal[k] * moved);
        }
    }

    let covered = triangles.iter().copied().filter(|triangle| {
        let above = |&v: &u32| bust.above_collar(points[v as usize]) > 0.0;
        !triangle.iter().all(above)
    });
    // Only the points in use, in their order.
    let covered: Vec<[u32; 3]> = covered.collect();
    let mut number = vec![u32::MAX; points.len()];
    for &v in covered.as_flattened() {
        number[v as usize] = 0;
    }
    let used: Vec<usize> = (0..points.len()).filter(|&v| number[v] == 0).collect();
    for (new, &v) in used.iter().enumerate() {
        number[v] = new as u32;
    }
    let normals = smooth_normals(&cloth, triangles);
    let trim = below_collar(points, &around, bust);
    Mesh {
        positions: used.iter().map(|&v| cloth[v].map(|k| k as f32)).collect(),
        normals: used.iter().map(|&v| normals[v]).collect(),
        uvs: used.iter().map(|&v| places[v]).collect(),
        surface: used
            .iter()
            .map(|&v| [0.0, 0.0, trim[v] as f32, 0.0])
            .collect(),
        indices: covered
            .as_flattened()
            .iter()
            .map(|&v| number[v as usize])
            .collect(),
        ..Default::default()
    }
}
