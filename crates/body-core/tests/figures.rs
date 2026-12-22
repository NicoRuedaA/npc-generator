//! Head and body make one closed surface, dressed from the collar down.

use std::collections::HashMap;

use body_core::BodyGenerator;
use face_core::{Detail, FaceGenerator, Presentation, Profile};

fn profiles() -> Vec<Profile> {
    let kinds = [
        Presentation::Masculine,
        Presentation::Feminine,
        Presentation::Neutral,
    ];
    (0..24)
        .map(|seed| Profile::new(seed, 16 + (seed * 2) as u8, kinds[seed as usize % 3]))
        .chain([Profile::classic(3, 25, Presentation::Neutral)])
        .collect()
}

#[test]
fn the_neck_joins_the_body() {
    let (faces, bodies) = (FaceGenerator::new(), BodyGenerator::new());
    let topology = faces.topology();
    for profile in profiles() {
        let figure = bodies.generate(&faces, &profile, Detail::Reduced);
        let plain = faces.generate(&profile, Detail::Reduced);
        // From the jaw up it is the face of the portraits.
        for (vertex, (a, b)) in figure
            .face
            .positions
            .iter()
            .zip(&plain.positions)
            .enumerate()
        {
            if topology.template[vertex][1] > 0.24 {
                assert_eq!(a, b, "{profile}");
            }
        }
        // No crease where they meet: neighboring triangles around the neck and
        // on the shoulders point nearly the same way.
        let mesh = &figure.body;
        let mut sides: HashMap<(u32, u32), [f64; 3]> = HashMap::new();
        let (mut sharpest, mut place) = (0f64, [0.0; 3]);
        for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
            let corner = [a, b, c].map(|v| mesh.positions[v as usize].map(f64::from));
            if corner.iter().any(|p| p[1] < 0.03 || p[0].abs() > 0.15) {
                continue;
            }
            let side =
                |k: usize| -> [f64; 3] { std::array::from_fn(|n| corner[k][n] - corner[0][n]) };
            let (u, v) = (side(1), side(2));
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let size = cross.iter().map(|k| k * k).sum::<f64>().sqrt();
            let normal = cross.map(|k| k / size);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if let Some(other) = sides.insert((from.min(to), from.max(to)), normal) {
                    let cosine: f64 = (0..3).map(|k| normal[k] * other[k]).sum();
                    let angle = cosine.clamp(-1.0, 1.0).acos().to_degrees();
                    if angle > sharpest {
                        sharpest = angle;
                        place = corner[0];
                    }
                }
            }
        }
        assert!(
            sharpest < 35.0,
            "{sharpest:.1} degrees at {place:.3?}: {profile}"
        );
    }
}

#[test]
fn the_surface_has_no_holes() {
    let (faces, bodies) = (FaceGenerator::new(), BodyGenerator::new());
    for profile in profiles() {
        let figure = bodies.generate(&faces, &profile, Detail::Reduced);
        let mesh = &figure.body;
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for &[a, b, c] in mesh.indices.as_chunks::<3>().0 {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *edges.entry((from.min(to), from.max(to))).or_default() +=
                    if from < to { 1 } else { -1 };
            }
        }
        // The only opening is the one of the collar.
        for (&(a, _), _) in edges.iter().filter(|&(_, &sides)| sides != 0) {
            let point = mesh.positions[a as usize].map(f64::from);
            assert!(
                figure.face.bust.above_collar(point) > -0.03,
                "{profile}: {point:?}"
            );
        }
        let lowest = mesh.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((f64::from(lowest) - figure.ground).abs() < 0.02, "{lowest}");
        let finite = mesh.positions.iter().chain(&mesh.normals).flatten();
        assert!(finite.into_iter().all(|value| value.is_finite()));
    }
}
