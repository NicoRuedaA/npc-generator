//! Shape changes on top of the head model: age, fullness, asymmetry, and what
//! sets the faces of men and women apart beyond its measurements.
//!
//! Every change is a soft push of a region of the average head, so all faces
//! share the same places.

use crate::math::{Vec3, add, lerp, lerp3, scale, smoothstep, sub};
use crate::random::{Randomizer, hash_seed};
use crate::{Presentation, Profile, Trait};

const MM: f64 = 0.001;

/// Soft region around `center`: 1 in the middle, fading over `size` (m).
fn bump(point: Vec3, center: Vec3, size: Vec3) -> f64 {
    let offset = sub(point, center);
    let square: f64 = (0..3).map(|k| (offset[k] / size[k]).powi(2)).sum();
    (-square).exp()
}

/// Region that moves as one piece and fades out near its border.
fn plateau(point: Vec3, center: Vec3, size: Vec3) -> f64 {
    let offset = sub(point, center);
    let square: f64 = (0..3).map(|k| (offset[k] / size[k]).powi(2)).sum();
    1.0 - smoothstep(0.55, 1.0, square.sqrt())
}

fn millimeters(value: Vec3) -> Vec3 {
    scale(value, MM)
}

/// Places on the average head for one half of the face.
struct Side {
    /// Sign of x.
    sign: f64,
    eye: Vec3,
    upper_lid: Vec3,
    lower_lid: Vec3,
    brow: Vec3,
    nostril: Vec3,
    mouth_corner: Vec3,
    cheek_edge: Vec3,
    jaw_edge: Vec3,
    ear: Vec3,
}

impl Side {
    fn new(landmarks: &[Vec3], left: bool) -> Self {
        let middle = |points: &[usize]| {
            let sum = points
                .iter()
                .fold([0.0; 3], |sum, &index| add(sum, landmarks[index]));
            scale(sum, 1.0 / points.len() as f64)
        };
        if left {
            Self {
                sign: 1.0,
                eye: middle(&[42, 45]),
                upper_lid: middle(&[43, 44]),
                lower_lid: middle(&[46, 47]),
                brow: middle(&[23, 24, 25]),
                nostril: landmarks[35],
                mouth_corner: landmarks[54],
                cheek_edge: landmarks[13],
                jaw_edge: landmarks[11],
                ear: add(landmarks[16], millimeters([6.0, 0.0, -12.0])),
            }
        } else {
            Self {
                sign: -1.0,
                eye: middle(&[36, 39]),
                upper_lid: middle(&[37, 38]),
                lower_lid: middle(&[40, 41]),
                brow: middle(&[18, 19, 20]),
                nostril: landmarks[31],
                mouth_corner: landmarks[48],
                cheek_edge: landmarks[3],
                jaw_edge: landmarks[5],
                ear: add(landmarks[0], millimeters([-6.0, 0.0, -12.0])),
            }
        }
    }

    /// Point `outward` mm to the side of `from`, `up` and `forward`.
    fn place(&self, from: Vec3, [outward, up, forward]: Vec3) -> Vec3 {
        add(from, millimeters([outward * self.sign, up, forward]))
    }

    /// Displacement (mm) with x pointing away from the middle of the face.
    fn push(&self, [outward, up, forward]: Vec3) -> Vec3 {
        [outward * self.sign, up, forward]
    }

    /// Lids, bags, folds and jowls that come with age (mm).
    fn age(&self, point: Vec3, sag: f64, bags: f64) -> Vec3 {
        let mut moved = [0.0; 3];
        let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(self.push(push), mask));

        // The skin above the lid folds over it; the lid itself stays on the eye.
        let above = smoothstep(1.5 * MM, 5.0 * MM, point[1] - self.upper_lid[1]);
        let hood = self.place(self.upper_lid, [4.0, 6.5, 0.0]);
        let hood = bump(point, hood, millimeters([13.0, 4.5, 14.0]));
        pull(sag * above * hood, [0.0, -2.8, 0.9]);
        let brow = bump(point, self.brow, millimeters([20.0, 8.0, 20.0]));
        pull(sag * brow, [0.0, -1.6, 0.0]);

        let below = smoothstep(1.5 * MM, 4.5 * MM, self.lower_lid[1] - point[1]);
        let bag = self.place(self.lower_lid, [0.0, -7.0, 0.0]);
        let bag = bump(point, bag, millimeters([11.0, 4.0, 14.0]));
        pull(bags * below * bag, [0.0, -0.3, 1.4]);
        let groove = self.place(self.lower_lid, [-3.0, -13.5, 0.0]);
        let groove = bump(point, groove, millimeters([12.0, 3.6, 16.0]));
        pull(bags * below * groove, [0.0, 0.0, -0.6]);

        let fold = lerp3(self.nostril, self.mouth_corner, 0.45);
        let crest = self.place(fold, [10.0, 0.0, 0.0]);
        let crest = bump(point, crest, millimeters([8.0, 14.0, 16.0]));
        pull(sag * crest, [0.6, -1.6, 1.9]);
        let crease = self.place(fold, [2.5, -1.0, 0.0]);
        let crease = bump(point, crease, millimeters([3.6, 13.0, 14.0]));
        pull(sag * crease, [0.0, 0.0, -1.0]);

        let hollow = self.place(self.mouth_corner, [15.0, 14.0, -8.0]);
        let hollow = bump(point, hollow, millimeters([12.0, 14.0, 18.0]));
        pull(sag * hollow, [-1.6, 0.0, -0.8]);
        let jowl = lerp3(self.jaw_edge, self.mouth_corner, 0.35);
        let jowl = bump(point, jowl, millimeters([15.0, 13.0, 20.0]));
        pull(sag * jowl, [2.0, -3.4, 0.8]);
        let corner = bump(point, self.mouth_corner, millimeters([8.0, 6.0, 12.0]));
        pull(sag * corner, [0.0, -1.3, 0.0]);
        moved
    }

    fn fullness(&self, point: Vec3, full: f64) -> Vec3 {
        let cheek = lerp3(self.cheek_edge, self.mouth_corner, 0.45);
        let cheek = bump(point, cheek, millimeters([24.0, 22.0, 32.0]));
        let edge = bump(point, self.jaw_edge, millimeters([18.0, 20.0, 34.0]));
        let strength = full * if full < 0.0 { 0.65 } else { 1.0 };
        let push = add(
            scale([4.2, -0.4, 2.4], cheek * strength),
            scale([3.4, -1.0, 0.6], edge * strength),
        );
        self.push(push)
    }
}

/// Random differences between both halves (mm).
struct Asymmetry {
    eyes: f64,
    brows: f64,
    corners: [f64; 2],
    nose: [f64; 2],
    mouth: f64,
    chin: f64,
    jaw: f64,
    cheeks: f64,
    ears: f64,
}

impl Asymmetry {
    fn of(seed: u32, amount: f64) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("{seed}:asymmetry")));
        let mut next = |limit: f64| (random.next_f64() * 2.0 - 1.0) * limit * amount;
        Self {
            eyes: next(2.2),
            brows: next(4.0),
            corners: [next(2.2), next(2.2)],
            nose: [next(4.0), next(1.0)],
            mouth: next(2.8),
            chin: next(4.5),
            jaw: next(4.5),
            cheeks: next(2.6),
            ears: next(5.0),
        }
    }

    fn side(&self, side: &Side, point: Vec3) -> Vec3 {
        let half = side.sign * 0.5;
        let mut moved = [0.0; 3];
        let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(push, mask));
        // The eyeball moves with its lids.
        let eye = plateau(point, side.eye, millimeters([34.0, 27.0, 60.0]));
        pull(eye, [0.0, self.eyes * half, 0.0]);
        let brow = bump(point, side.brow, millimeters([22.0, 7.0, 24.0]));
        let clear = smoothstep(4.0 * MM, 10.0 * MM, point[1] - side.upper_lid[1]);
        pull(brow * clear, [0.0, self.brows * half, 0.0]);
        let corner = bump(point, side.mouth_corner, millimeters([12.0, 9.0, 18.0]));
        let lift = self.corners[usize::from(side.sign > 0.0)];
        pull(corner, [0.0, lift, 0.0]);
        let jaw = bump(point, side.jaw_edge, millimeters([22.0, 24.0, 36.0]));
        pull(jaw, [self.jaw * 0.5, 0.0, 0.0]);
        let cheek = lerp3(side.cheek_edge, side.nostril, 0.5);
        let cheek = bump(point, cheek, millimeters([20.0, 18.0, 28.0]));
        pull(cheek, [self.cheeks * 0.5, 0.0, self.cheeks * half]);
        let ear = plateau(point, side.ear, millimeters([32.0, 52.0, 46.0]));
        pull(ear, [0.0, self.ears * half, 0.0]);
        moved
    }
}

/// Brow ridge, lips, jaw angle and neck; `amount` is 1 for men, -1 for women.
fn presentation(side: &Side, point: Vec3, amount: f64) -> Vec3 {
    let mut moved = [0.0; 3];
    let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(side.push(push), mask));
    let ridge = side.place(side.brow, [-6.0, 1.0, 0.0]);
    let clear = smoothstep(0.0, 11.0 * MM, point[1] - side.upper_lid[1])
        * smoothstep(-6.0 * MM, 8.0 * MM, side.sign * point[0]);
    let ridge = bump(point, ridge, millimeters([20.0, 7.5, 24.0])) * clear;
    pull(ridge, [0.0, -0.5 * amount, 1.5 * amount]);
    let angle = side.place(side.jaw_edge, [0.0, 4.0, -8.0]);
    let angle = bump(point, angle, millimeters([18.0, 17.0, 24.0]));
    pull(angle, [2.4 * amount, -1.4 * amount, 0.0]);
    // Softer, higher cheeks.
    let cheek = side.place(side.lower_lid, [9.0, -19.0, 0.0]);
    let cheek = bump(point, cheek, millimeters([15.0, 12.0, 26.0]));
    pull(cheek, [0.4 * -amount, 0.3 * -amount, 1.3 * -amount]);
    moved
}

/// Lower the upper lids over the eyeballs (mm).
pub(crate) fn drop_lids(drop: f64, landmarks: &[Vec3], template: &[Vec3], positions: &mut [Vec3]) {
    if drop == 0.0 {
        return;
    }
    let sides = [true, false].map(|left| Side::new(landmarks, left));
    for (position, &point) in positions.iter_mut().zip(template) {
        for side in &sides {
            // The edge moves most; the lower lid and the eyeball stay.
            let height = point[1] - side.upper_lid[1];
            let edge = smoothstep(-3.5 * MM, -0.5 * MM, height)
                * (1.0 - smoothstep(1.0 * MM, 12.0 * MM, height));
            let across = (-((point[0] - side.upper_lid[0]) / (11.0 * MM)).powi(2)).exp();
            let front = smoothstep(-9.0 * MM, -3.0 * MM, point[2] - side.upper_lid[2]);
            let amount = edge * across * front;
            *position = add(
                *position,
                millimeters([0.0, -drop * amount, 0.45 * drop * amount]),
            );
        }
    }
}

/// Keep the mouth within `most` times the width of the average one: a wide
/// mouth and an expression that stretches it add up.
pub(crate) fn limit_mouth(
    most: f64,
    own: &[Vec3],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    let width = |points: &[Vec3]| (points[54][0] - points[48][0]).abs();
    let shrink = most * width(landmarks) / width(own).max(1e-6);
    if shrink >= 1.0 {
        return;
    }
    let middle = (own[48][0] + own[54][0]) / 2.0;
    let line = landmarks[62];
    for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
        let near = (1.0 - smoothstep(26.0 * MM, 58.0 * MM, x.abs()))
            * (1.0 - smoothstep(12.0 * MM, 32.0 * MM, (y - line[1]).abs()))
            * smoothstep(-60.0 * MM, -35.0 * MM, z - line[2]);
        position[0] += (position[0] - middle) * (shrink - 1.0) * near;
    }
}

/// A smile that reaches the eyes: the cheeks bunch up under them.
pub(crate) fn raise_cheeks(
    amount: f64,
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if amount == 0.0 {
        return;
    }
    let sides = [true, false].map(|left| Side::new(landmarks, left));
    for (position, &point) in positions.iter_mut().zip(template) {
        for side in &sides {
            let below = smoothstep(1.0 * MM, 7.0 * MM, side.lower_lid[1] - point[1]);
            let apple = side.place(side.lower_lid, [7.0, -17.0, 0.0]);
            let apple = bump(point, apple, millimeters([14.0, 10.0, 24.0])) * below;
            // The fold from the nose to the mouth stays behind.
            let fold = lerp3(side.nostril, side.mouth_corner, 0.4);
            let fold = side.place(fold, [4.0, 0.0, 0.0]);
            let fold = bump(point, fold, millimeters([4.5, 13.0, 16.0]));
            let push = add(scale([0.8, 2.4, 3.0], apple), scale([0.0, 0.0, -1.1], fold));
            *position = add(*position, millimeters(side.push(scale(push, amount))));
        }
    }
}

/// Raise the inner and outer halves of the brows (mm); the lids stay.
pub(crate) fn move_brows(
    [inner, outer]: [f64; 2],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if inner == 0.0 && outer == 0.0 {
        return;
    }
    let sides = [true, false].map(|left| Side::new(landmarks, left));
    let ends = [[22, 25], [21, 18]];
    for (position, &point) in positions.iter_mut().zip(template) {
        let mut rise = 0.0;
        let mut pinch = 0.0;
        for (side, [near, far]) in sides.iter().zip(ends) {
            let clear = smoothstep(-2.0 * MM, 15.0 * MM, point[1] - side.upper_lid[1]);
            let near = bump(point, landmarks[near], millimeters([11.0, 10.0, 24.0])) * clear;
            let far = bump(point, landmarks[far], millimeters([13.0, 10.0, 24.0])) * clear;
            // Between the brows both sides overlap; the skin must not fold.
            let half = smoothstep(-6.0 * MM, 6.0 * MM, side.sign * point[0]);
            let near = near * half;
            rise += inner * near + outer * far;
            // Lowered brows also draw together.
            pinch += side.sign * 0.35 * inner.min(0.0) * near;
        }
        *position = add(*position, millimeters([pinch, rise, 0.0]));
    }
}

/// Move the vertices of a head to the age and build of the player.
pub(crate) fn reshape(
    profile: &Profile,
    template: &[Vec3],
    landmarks: &[Vec3],
    positions: &mut [Vec3],
) {
    let Some(variation) = profile.variation() else {
        return;
    };
    let years = ((f64::from(profile.age()) - 24.0) / 36.0).clamp(0.0, 1.0);
    let sag = years * lerp(0.3, 1.5, variation.amount(Trait::Sagging));
    let bags = sag * 0.8 + variation.amount(Trait::DarkCircles) * 0.35;
    let full = variation.offset(Trait::Fullness);
    let under_chin = 0.55 * sag + full.max(0.0);
    let sex = match profile.presentation() {
        Presentation::Masculine => 1.0,
        Presentation::Feminine => -1.0,
        Presentation::Neutral => 0.0,
    };
    let mut neck_width = 1.0 + 0.055 * sex + 0.05 * full.max(0.0);
    if profile.broad {
        // Half the width of the neck, compared with the average one.
        let half = |points: &[Vec3]| {
            let band = template.iter().zip(points);
            band.filter(|(point, _)| (0.15..0.17).contains(&point[1]))
                .fold(0.0, |most, (_, moved)| moved[0].abs().max(most))
        };
        let own = half(positions) / half(template).max(1e-6);
        neck_width *= (0.95 / own.max(0.5)).max(1.0);
    }
    let neck_z = landmarks[0][2] - 0.004;
    let uneven = Asymmetry::of(profile.seed(), variation.amount(Trait::Asymmetry));

    let sides = [false, true].map(|left| Side::new(landmarks, left));
    let [chin, nose, mouth] = [8, 30, 66].map(|index| landmarks[index]);
    let throat = add(chin, millimeters([0.0, -9.0, -26.0]));
    for (position, &point) in positions.iter_mut().zip(template) {
        let mut moved = [0.0; 3];
        for side in &sides {
            // Both halves meet softly in the middle.
            let own = smoothstep(-6.0 * MM, 6.0 * MM, point[0] * side.sign);
            if own > 0.0 {
                let push = add(
                    add(side.age(point, sag, bags), side.fullness(point, full)),
                    add(uneven.side(side, point), presentation(side, point, sex)),
                );
                moved = add(moved, scale(push, own));
            }
        }
        let throat = bump(point, throat, millimeters([30.0, 15.0, 26.0]));
        moved = add(moved, scale([0.0, -6.5, 1.5], throat * under_chin));
        let tip = bump(point, nose, millimeters([16.0, 18.0, 24.0]));
        let nose = [uneven.nose[0], uneven.nose[1] - 1.3 * sag, 0.0];
        moved = add(moved, scale(nose, tip));
        let lips = bump(point, mouth, millimeters([30.0, 16.0, 30.0]));
        moved = add(moved, scale([uneven.mouth, 0.0, 0.0], lips));
        let chin = bump(point, chin, millimeters([24.0, 20.0, 34.0]));
        moved = add(moved, scale([uneven.chin, 0.0, 0.0], chin));
        *position = add(*position, millimeters(moved));
        let neck = 1.0 - smoothstep(0.135, 0.195, point[1]);
        let width = lerp(1.0, neck_width, neck);
        position[0] *= width;
        position[2] = neck_z + (position[2] - neck_z) * width;
    }
}
