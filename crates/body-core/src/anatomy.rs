//! The naked shape of one player, standing and in a pose.

use face_core::{Measure, Presentation, Profile, Randomizer, hash_seed};

use crate::data::{Data, GROUND, STATURE, Shape, joint};
use crate::math::{Transform, Vec3, add, scale, sub};

/// How much of a longer body is longer bones; the rest is a larger body.
/// Must match `BONES` of `tools/build_body.py`.
const BONES: f64 = 0.5;

/// A body of its own size, before it takes a pose.
pub struct Anatomy {
    pub points: Vec<Vec3>,
    pub joints: Vec<Vec3>,
    /// Size compared with the average body.
    pub size: f64,
}

impl Anatomy {
    pub fn of(data: &Data, profile: &Profile) -> Self {
        let physique = profile.physique();
        let woman = match profile.presentation() {
            Presentation::Masculine => 0.0,
            Presentation::Feminine => 1.0,
            Presentation::Neutral => 0.5,
        };
        let weight = physique.offset(Measure::Weight);
        let muscle = physique.offset(Measure::Muscle);
        // The reference is a player of about seventy.
        let old = ((f64::from(profile.age()) - 35.0) / 35.0).max(0.0);
        let mut amounts = vec![0.0; data.shapes.len()];
        for (share, [base, heavy, lean, muscular, aged]) in [
            (
                1.0 - woman,
                [
                    Shape::Man,
                    Shape::ManHeavy,
                    Shape::ManLean,
                    Shape::ManMuscular,
                    Shape::ManOld,
                ],
            ),
            (
                woman,
                [
                    Shape::Woman,
                    Shape::WomanHeavy,
                    Shape::WomanLean,
                    Shape::WomanMuscular,
                    Shape::WomanOld,
                ],
            ),
        ] {
            amounts[base as usize] = share;
            amounts[heavy as usize] = share * weight.max(0.0);
            amounts[lean as usize] = share * (-weight).max(0.0);
            // Fewer muscles than the average take less away than many add.
            amounts[muscular as usize] = share * if muscle < 0.0 { 0.5 } else { 1.0 } * muscle;
            amounts[aged as usize] = share * old;
        }
        amounts[Shape::Legs as usize] = physique.offset(Measure::Legs);
        amounts[Shape::Shoulders as usize] = physique.offset(Measure::Shoulders);
        amounts[Shape::Waist as usize] = 1.5 * physique.offset(Measure::Waist);
        for (k, amount) in amounts[Shape::Own as usize..].iter_mut().enumerate() {
            let text = format!("{}:body:own:{k}", profile.seed());
            let mut random = Randomizer::new(hash_seed(&text));
            let sum: f64 = (0..3).map(|_| random.next_f64()).sum();
            *amount = (sum / 3.0 - 0.5) * 3.0;
        }

        let wide = |point: &[f32; 3]| point.map(f64::from);
        let mut points: Vec<Vec3> = data.points.iter().map(wide).collect();
        let mut joints: Vec<Vec3> = data.joints.iter().map(wide).collect();
        let mut apply = |shape: usize, amount: f64| {
            let movement = &data.shapes[shape];
            for (point, by) in points.iter_mut().zip(&movement.points) {
                *point = add(*point, scale(wide(by), amount));
            }
            for (joint, by) in joints.iter_mut().zip(&movement.joints) {
                *joint = add(*joint, scale(wide(by), amount));
            }
        };
        for (shape, &amount) in amounts.iter().enumerate() {
            if amount != 0.0 {
                apply(shape, amount);
            }
        }
        // The head keeps its size, so the body makes up for the whole height.
        let top = STATURE + GROUND;
        let height = f64::from(physique.get(Measure::Height)) / 100.0;
        let neck = f64::from(data.joints[joint::NECK][1]);
        let extra = (height - STATURE) / (neck - GROUND);
        apply(Shape::Taller as usize, extra * BONES);
        // Every shape grows from its middle; the neck stays below the head.
        let base = data.joints[joint::NECK].map(f64::from);
        let back = sub(base, joints[joint::NECK]);
        for point in points.iter_mut().chain(&mut joints) {
            *point = add(*point, back);
        }
        let sole = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let size = (base[1] - (top - height)) / (base[1] - sole);
        for point in points.iter_mut().chain(&mut joints) {
            *point = add(base, scale(sub(*point, base), size));
        }
        Self {
            points,
            joints,
            size,
        }
    }

    /// Transform of every point into a pose. The head stays where it is.
    pub fn pose(&self, data: &Data, turns: &[[f32; 4]]) -> Vec<Transform> {
        let turns = &self.with_room(data, turns);
        let places = self.places(data, turns);
        let back = sub(self.joints[joint::HEAD], places[joint::HEAD]);
        let parts: Vec<Transform> = data
            .parts
            .iter()
            .zip(turns)
            .map(|(&joint, &turn)| {
                Transform::around(turn, self.joints[joint], add(places[joint], back))
            })
            .collect();
        data.follows
            .iter()
            .map(|(part, share)| {
                Transform::blend(
                    part.iter()
                        .zip(share)
                        .map(|(&part, &share)| (parts[part as usize], f64::from(share) / 255.0)),
                )
            })
            .collect()
    }

    /// Where the joints go.
    fn places(&self, data: &Data, turns: &[[f32; 4]]) -> Vec<Vec3> {
        let mut places: Vec<Vec3> = Vec::with_capacity(self.joints.len());
        let mut own: Vec<Transform> = Vec::with_capacity(self.joints.len());
        for (k, &rest) in self.joints.iter().enumerate() {
            let place = data.parents[k].map_or(rest, |parent| own[parent].point(rest));
            places.push(place);
            own.push(Transform::around(turns[k], rest, place));
        }
        places
    }

    /// Hanging arms go around wide hips.
    fn with_room(&self, data: &Data, turns: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let mut turns = turns.to_vec();
        // Half the width of the trunk, from the hips to the waist.
        let trunk = self.points[data.active.len()..].iter().enumerate();
        let head = data.share.len();
        let width = trunk
            .filter(|(k, _)| {
                let [along, height] = data.places[head + k];
                along < 0.0 && (0.80..1.10).contains(&height)
            })
            .map(|(_, point)| point[0].abs())
            .fold(0.0, f64::max);
        for (chain, sign) in joint::ARMS.into_iter().zip([-1.0, 1.0]) {
            let [shoulder, elbow, wrist] = chain;
            for _ in 0..12 {
                let places = self.places(data, &turns);
                let out = |k: usize| (places[k][0] - places[joint::SPINE[0]][0]) * sign;
                let low = places[wrist][1] < places[joint::SPINE[1]][1];
                let ahead = (places[wrist][2] - places[joint::SPINE[0]][2]).abs() > 0.2;
                if !low || ahead || out(wrist) > width + 0.055 && out(elbow) > width + 0.045 {
                    break;
                }
                let (sin, cos) = (sign * 1.5f64.to_radians()).sin_cos();
                for (part, turn) in turns.iter_mut().enumerate() {
                    let mut at = Some(data.parts[part]);
                    while let Some(k) = at.filter(|&k| k != shoulder) {
                        at = data.parents[k];
                    }
                    if at.is_some() {
                        // Once more around the line of sight.
                        let [x, y, z, w] = turn.map(f64::from);
                        *turn = [
                            cos * x - sin * y,
                            cos * y + sin * x,
                            cos * z + sin * w,
                            cos * w - sin * z,
                        ]
                        .map(|value| value as f32);
                    }
                }
            }
        }
        turns
    }
}
