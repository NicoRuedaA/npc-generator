//! Colors and styles derived from a [`Profile`].

use crate::math::{Vec3, luminance, round_to, srgb_to_linear};
use crate::random::{Randomizer, hash_seed};
use crate::{Feature, Presentation, Profile, Rgb};

pub(crate) const SKIN_TONES: [u32; 8] = [
    0xe6bc9e, 0xdba684, 0xcc9570, 0xb67e5e, 0x9b6546, 0x7c4c33, 0x5e3a27, 0x44291d,
];
const IRIS_COLORS: [u32; 4] = [0x4a2c1a, 0x7a5a31, 0x4b7fae, 0x4e7c55];
pub(crate) const HAIR_COLORS: [u32; 8] = [
    0x1b1612, 0x33231a, 0x4f3524, 0x7a5a3e, 0xbca076, 0xa47b48, 0x743a27, 0x8c8984,
];
const GREY_HAIR: u32 = 0xbdbab3;

/// sRGB channels in 0..1.
pub(crate) fn color(hex: u32) -> Vec3 {
    Rgb(hex)
        .channels()
        .map(|channel| f64::from(channel) / 255.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairPattern {
    Plain,
    Curly,
    Braids,
    Bun,
    SidePart,
    CenterPart,
}

/// Hair region and volume, in millimeters around the hairline.
#[derive(Clone, Copy, Debug)]
pub struct HairStyle {
    /// Catalog value of [`Feature::Hair`].
    pub index: usize,
    pub hairline: f64,
    pub thickness: f64,
    pub top: f64,
    pub fade: f64,
    pub back: f64,
    pub texture: f64,
    pub pattern: HairPattern,
}

impl HairStyle {
    fn catalog(index: usize) -> Self {
        use HairPattern::{Braids, Bun, CenterPart, Curly, Plain, SidePart};
        // hairline, thickness, top, fade, back, texture
        let (values, pattern) = [
            ([0.0, 0.8, 0.4, 0.0, 0.0, 0.25], Plain),
            ([-2.0, 2.0, 11.0, 0.8, 0.0, 0.3], Plain),
            ([-8.0, 3.0, 4.0, 0.35, 2.0, 0.2], Plain),
            ([0.0, 3.0, 27.0, 0.85, 3.0, 0.4], SidePart),
            ([-3.0, 9.0, 8.0, 0.0, -12.0, 0.35], Plain),
            ([-4.0, 11.0, 19.0, 0.0, -18.0, 0.4], CenterPart),
            ([-3.0, 16.0, 20.0, 0.0, -8.0, 1.0], Curly),
            ([-3.0, 12.0, 9.0, 0.0, -42.0, 0.4], Plain),
            ([-4.0, 14.0, 10.0, 0.0, -54.0, 0.45], Plain),
            ([0.0, 1.5, 19.0, 1.0, 4.0, 0.3], Plain),
            ([-1.0, 6.0, 4.0, 0.0, -16.0, 0.5], Braids),
            ([-1.0, 4.0, 3.0, 0.0, -6.0, 0.3], Bun),
        ][index];
        let [hairline, thickness, top, fade, back, texture] = values;
        Self {
            index,
            hairline,
            thickness,
            top,
            fade,
            back,
            texture,
            pattern,
        }
    }
}

/// Eyebrow shape, in millimeters across the brow.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrowStyle {
    pub index: usize,
    pub thickness: f64,
    pub arch: f64,
    pub peak: f64,
    pub length: f64,
    pub density: f64,
    pub offset: f64,
    pub angular: bool,
}

impl BrowStyle {
    fn catalog(index: usize) -> Self {
        // thickness, arch, peak, length, density, offset
        let [thickness, arch, peak, length, density, offset] = [
            [5.0, 1.6, 0.55, 1.0, 0.8, 0.0],
            [5.0, 0.2, 0.55, 1.0, 0.85, 0.0],
            [4.4, 3.6, 0.55, 1.0, 0.85, 0.0],
            [7.5, 1.4, 0.55, 1.05, 0.95, 0.0],
            [5.0, 1.0, 0.5, 0.75, 0.85, 0.0],
            [5.0, 3.2, 0.68, 1.0, 0.9, 0.0],
            [5.2, 1.2, 0.55, 1.0, 0.85, -3.0],
            [4.8, 2.0, 0.55, 1.0, 0.8, 3.0],
        ][index];
        let angular = index == 5;
        Self {
            index,
            thickness,
            arch,
            peak,
            length,
            density,
            offset,
            angular,
        }
    }
}

/// Hair pigment; aging replaces a fraction of the strands with grey ones.
#[derive(Clone, Copy, Debug)]
pub struct Pigment {
    pub base: Vec3,
    pub grey: Vec3,
    pub grey_fraction: f64,
}

impl Pigment {
    /// Average color over all strands.
    pub fn mean(&self) -> Vec3 {
        [0, 1, 2].map(|k| self.base[k] + (self.grey[k] - self.base[k]) * self.grey_fraction)
    }
}

/// Colors are sRGB in 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Appearance {
    pub skin: Vec3,
    pub lip: Vec3,
    pub iris: Vec3,
    pub hair: Pigment,
    pub beard: Pigment,
    pub brow: Pigment,
    pub hair_style: Option<HairStyle>,
    pub(crate) beard_style: usize,
    pub(crate) brow_style: BrowStyle,
    pub freckles: bool,
    pub scar: bool,
    pub glasses: bool,
    /// Wrinkle strength, 0..1.
    pub age_shading: f64,
    pub kit_primary: Vec3,
    pub kit_secondary: Vec3,
}

impl Appearance {
    pub fn of(profile: &Profile) -> Self {
        let seed = profile.seed();
        let age = f64::from(profile.age());
        let get = |feature| profile.get(feature) as usize;

        let tone = get(Feature::Skin);
        let mut random = Randomizer::new(hash_seed(&format!("gnm-player:skin:{tone}:{seed}")));
        let tint = 1.0 + (random.next_f64() - 0.5) * 0.06;
        let warmth = (random.next_f64() - 0.5) * 0.04;
        let base = color(SKIN_TONES[tone]);
        let skin = [
            base[0] * tint + warmth,
            base[1] * tint,
            base[2] * tint - warmth,
        ]
        .map(|channel| channel.clamp(0.0, 1.0));

        let hair = color(HAIR_COLORS[get(Feature::HairColor)]);
        let pigment = |shade: f64, start: f64, years: f64, limit: f64| Pigment {
            base: hair.map(|channel| channel * shade),
            grey: color(GREY_HAIR),
            grey_fraction: ((age - start) / years).clamp(0.0, limit),
        };
        let hair_style = (get(Feature::HairVisible) == 1).then(|| {
            let mut style = HairStyle::catalog(get(Feature::Hair));
            let recession = if seed.is_multiple_of(3) { 9.0 } else { 3.0 };
            style.hairline += ((age - 30.0) / 30.0).clamp(0.0, 1.0) * recession;
            style
        });
        const LIP: Vec3 = [0.62, 0.30, 0.30];
        Self {
            skin,
            lip: [0, 1, 2].map(|k| skin[k] + (LIP[k] - skin[k]) * 0.38),
            iris: color(IRIS_COLORS[get(Feature::EyeColor)]),
            hair: pigment(1.0, 34.0, 30.0, 0.75),
            beard: pigment(0.86, 30.0, 32.0, 0.8),
            brow: pigment(0.68, 46.0, 30.0, 0.5),
            hair_style,
            beard_style: get(Feature::Beard),
            brow_style: BrowStyle::catalog(get(Feature::Brows)),
            freckles: get(Feature::Freckles) == 1,
            scar: get(Feature::Scar) == 1,
            glasses: get(Feature::Glasses) == 1,
            age_shading: ((age - 28.0) / 32.0).clamp(0.0, 1.0),
            kit_primary: color(profile.kit().primary.0),
            kit_secondary: color(profile.kit().secondary.0),
        }
    }
}

/// Seed-stable regional skin variation.
#[derive(Clone, Copy, Debug)]
pub struct SkinRegions {
    pub lightness: f64,
    pub redness: f64,
    pub periorbital: f64,
    pub beard_shadow: f64,
    pub oiliness: f64,
    pub mottle_offset: Vec3,
}

impl SkinRegions {
    pub fn of(profile: &Profile) -> Self {
        let tone = color(SKIN_TONES[profile.get(Feature::Skin) as usize]).map(srgb_to_linear);
        let lightness = ((luminance(tone).cbrt() - 0.28) / (0.8 - 0.28)).clamp(0.0, 1.0);
        let mut random = Randomizer::new(hash_seed(&format!(
            "gnm-player:skin-regions:{}",
            profile.seed()
        )));
        let mut jitter = || random.next_f64() * 2.0 - 1.0;
        let age = ((f64::from(profile.age()) - 16.0) / 44.0).clamp(0.0, 1.0);
        let (redness, periorbital, beard, oil) = (jitter(), jitter(), jitter(), jitter());
        let mottle_offset = [jitter(), jitter(), jitter()].map(|value| round_to(value * 50.0, 3));
        let beard_shadow = if profile.presentation() == Presentation::Masculine {
            (0.7 + 0.2 * beard) * if profile.age() < 18 { 0.35 } else { 1.0 }
        } else {
            0.0
        };
        let level = |value: f64, limit: f64| round_to(value.clamp(0.0, limit), 4);
        Self {
            lightness: round_to(lightness, 4),
            redness: level(
                (0.8 + 0.18 * redness + 0.15 * age) * (0.3 + 0.7 * lightness),
                1.2,
            ),
            periorbital: level(0.55 + 0.15 * periorbital + 0.3 * age, 1.0),
            beard_shadow: level(beard_shadow, 1.0),
            oiliness: level(0.55 + 0.3 * oil - 0.2 * age, 1.0),
            mottle_offset,
        }
    }
}
