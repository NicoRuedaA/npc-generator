//! How each catalog hairstyle is cut and combed.

use crate::appearance::HairStyle;
use crate::math::lerp;

/// Direction field that strands follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comb {
    /// Natural growth from the crown whorl.
    Growth,
    Forward,
    SidePart,
    Tousled,
    CenterPart,
    Outward,
    /// Straight away from the head, and a little up.
    Round,
    Long,
    LongSide,
    Quiff,
    Braid,
    Bun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parting {
    None,
    Side,
    Center,
    /// Slightly off-center.
    Natural,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Braids {
    pub rows: usize,
    /// Angle that the rows span across the head, and where the middle ones
    /// start above the forehead.
    pub spread: f64,
    pub start: f64,
    pub period_mm: f64,
    pub half_width_mm: f64,
    pub fibers: usize,
    pub tail_mm: f64,
    pub band_mm: f64,
    /// Free ends hang each in a way of its own.
    pub loose: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BunWrap {
    pub strands: usize,
    pub turns: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Groom {
    pub count: usize,
    pub segments: usize,
    /// Millimeters on top, fringe, sides, back and nape.
    pub length: [f64; 5],
    /// Relative length variation.
    pub jitter: f64,
    /// Root angle (degrees) on top and at the sides.
    pub lift: [f64; 2],
    pub comb: Comb,
    /// How tightly strands follow the comb.
    pub follow: f64,
    pub gravity: f64,
    /// Pull of the tips towards the nearest guide.
    pub clump: f64,
    pub clump_power: f64,
    /// Random deviation at the tip (mm).
    pub frizz: f64,
    /// Fraction of stray strands.
    pub flyaway: f64,
    /// Root half-width (mm).
    pub width: f64,
    /// Range of heights inside the hair volume.
    pub layer: [f64; 2],
    /// Remaining length fraction at the bottom of a fade.
    pub fade_floor: f64,
    /// Radius and pitch (mm).
    pub curl: Option<[f64; 2]>,
    /// Amplitude and wavelength (mm).
    pub wave: Option<[f64; 2]>,
    pub part: Parting,
    /// Painted root density under the strands.
    pub scalp_tint: f64,
    /// Fraction of fine short hairs along the hairline.
    pub baby: f64,
    pub bumps: f64,
    pub volume_scale: f64,
    /// Comb along the scalp rather than off it.
    pub tangent: bool,
    /// Extra strand width where hair hangs free of the scalp.
    pub hang: f64,
    pub hairline_softness: f64,
    /// Height on the average head (m) where hanging hair ends.
    pub hem: Option<f64>,
    pub braids: Option<Braids>,
    pub bun: Option<BunWrap>,
}

impl Groom {
    /// The catalog cut with the length and untidiness of one player.
    pub fn of(style: &HairStyle) -> Self {
        let mut groom = GROOMS[style.index];
        let HairStyle {
            length_scale,
            mess,
            varied,
            ..
        } = *style;
        // Braids and buns keep their build.
        if groom.braids.is_none() && groom.bun.is_none() {
            let [.., back, nape] = groom.length;
            groom.length = groom.length.map(|length| length * length_scale);
            if varied && groom.curl.is_some() {
                // Curls stand off the neck: longer ones would stick out there.
                groom.length[3] = back * length_scale.min(1.0) * 0.8;
                groom.length[4] = nape * length_scale.min(1.0) * 0.5;
            }
            if length_scale > 1.0 {
                groom.segments = (groom.segments as f64 * length_scale).round() as usize;
            }
        }
        if varied {
            // Nobody's hair starts at a line.
            // Hair combed along it, away from a parting, must not cross the forehead.
            groom.hairline_softness *= match groom.part {
                Parting::None => 3.8,
                _ => 1.8,
            };
            groom.baby += 0.32;
            let longest = groom.length.iter().copied().fold(0.0, f64::max);
            if groom.braids.is_none() && groom.bun.is_none() && longest > 12.0 {
                // Real hair falls in uneven locks, not in one smooth shell.
                groom.jitter += 0.12;
                groom.bumps += 0.16;
                groom.flyaway += 0.012;
                groom.clump = (groom.clump * 1.35).min(0.7);
                groom.frizz *= 1.2;
            }
            if matches!(groom.comb, Comb::Bun | Comb::Quiff) {
                // Hair combed back leaves the hairline in full view.
                groom.count = groom.count * 8 / 5;
                groom.length[3] *= 0.75;
                groom.length[4] *= 0.6;
            }
            if let Some(braids) = &mut groom.braids {
                braids.rows = 14;
                braids.spread = 2.17;
                braids.start = 0.97;
                braids.loose = true;
                braids.fibers = 18;
            }
            if groom.hang > 0.0 && groom.curl.is_none() {
                // Layers instead of one straight cut.
                groom.jitter += 0.06;
                // Hanging hair closes in front of the neck and the collar.
                groom.count = groom.count * 7 / 5;
                groom.frizz *= lerp(1.0, 0.55, style.waviness);
                groom.segments += if style.waviness > 0.35 { 6 } else { 3 };
                groom.clump = groom.clump.max(lerp(0.3, 0.6, style.waviness));
                groom.hang *= 1.12;
                let [_, _, side, _, nape] = groom.length;
                if side > nape {
                    const SIDE_ROOTS: f64 = 0.33;
                    groom.hem = Some(SIDE_ROOTS - side / 1000.0);
                }
            }
        }
        if style.frizz > 0.0 && groom.braids.is_none() && groom.bun.is_none() {
            groom.frizz *= 1.0 + 3.0 * style.frizz;
            groom.flyaway += 0.05 * style.frizz;
            groom.clump *= 1.0 - 0.6 * style.frizz;
        }
        if mess > 0.0 {
            // Short stubble cannot be untidy.
            let longest = groom.length.iter().copied().fold(0.0, f64::max);
            let mess = mess * (longest / 20.0).min(1.0);
            groom.frizz *= 1.0 + 1.6 * mess;
            groom.flyaway += 0.035 * mess;
            groom.jitter += 0.22 * mess;
            groom.bumps += 0.3 * mess;
            groom.follow *= 1.0 - 0.3 * mess;
            groom.lift = groom.lift.map(|angle| angle + 12.0 * mess);
        }
        groom
    }
}

const BASE: Groom = Groom {
    count: 9000,
    segments: 6,
    length: [40.0, 40.0, 30.0, 30.0, 20.0],
    jitter: 0.22,
    lift: [25.0, 12.0],
    comb: Comb::Growth,
    follow: 0.45,
    gravity: 0.0,
    clump: 0.3,
    clump_power: 1.6,
    frizz: 0.6,
    flyaway: 0.012,
    width: 0.055,
    layer: [0.3, 1.0],
    fade_floor: 0.08,
    curl: None,
    wave: None,
    part: Parting::None,
    scalp_tint: 0.92,
    baby: 0.35,
    bumps: 0.12,
    volume_scale: 1.0,
    tangent: true,
    hang: 0.0,
    hairline_softness: 1.0,
    hem: None,
    braids: None,
    bun: None,
};

/// One groom per value of [`crate::Feature::Hair`].
pub(super) static GROOMS: [Groom; 16] = [
    // Buzz cut
    Groom {
        count: 12600,
        segments: 2,
        length: [3.2, 3.0, 2.4, 2.4, 2.0],
        jitter: 0.3,
        lift: [32.0, 26.0],
        follow: 0.7,
        clump: 0.0,
        frizz: 0.05,
        flyaway: 0.0,
        width: 0.04,
        layer: [0.8, 1.0],
        scalp_tint: 0.55,
        baby: 0.2,
        hairline_softness: 2.4,
        ..BASE
    },
    // Textured crop with fade
    Groom {
        count: 12600,
        segments: 5,
        length: [44.0, 38.0, 13.0, 11.0, 6.0],
        jitter: 0.28,
        lift: [42.0, 14.0],
        comb: Comb::Forward,
        follow: 0.4,
        clump: 0.45,
        clump_power: 1.3,
        frizz: 1.6,
        flyaway: 0.02,
        width: 0.05,
        scalp_tint: 0.9,
        bumps: 0.3,
        ..BASE
    },
    // Caesar crop
    Groom {
        count: 11700,
        segments: 4,
        length: [22.0, 20.0, 15.0, 14.0, 10.0],
        jitter: 0.2,
        lift: [24.0, 16.0],
        comb: Comb::Forward,
        follow: 0.6,
        clump: 0.25,
        frizz: 0.5,
        flyaway: 0.008,
        width: 0.05,
        scalp_tint: 0.9,
        fade_floor: 0.25,
        ..BASE
    },
    // Swept side part with faded sides
    Groom {
        count: 9900,
        segments: 8,
        length: [82.0, 88.0, 11.0, 10.0, 5.0],
        jitter: 0.18,
        lift: [46.0, 14.0],
        comb: Comb::SidePart,
        follow: 0.42,
        clump: 0.42,
        frizz: 1.0,
        part: Parting::Side,
        scalp_tint: 0.9,
        fade_floor: 0.07,
        volume_scale: 0.8,
        ..BASE
    },
    // Tousled medium
    Groom {
        count: 8100,
        segments: 10,
        length: [90.0, 78.0, 62.0, 62.0, 26.0],
        jitter: 0.3,
        lift: [30.0, 14.0],
        comb: Comb::Tousled,
        follow: 0.38,
        gravity: 0.55,
        clump: 0.36,
        frizz: 2.2,
        flyaway: 0.015,
        width: 0.065,
        bumps: 0.2,
        volume_scale: 0.75,
        hang: 1.15,
        ..BASE
    },
    // Center-parted bob
    Groom {
        count: 7600,
        segments: 11,
        length: [135.0, 128.0, 112.0, 104.0, 80.0],
        jitter: 0.12,
        lift: [18.0, 8.0],
        comb: Comb::CenterPart,
        follow: 0.4,
        gravity: 0.7,
        clump: 0.16,
        frizz: 1.0,
        width: 0.07,
        part: Parting::Center,
        volume_scale: 0.42,
        hang: 1.15,
        ..BASE
    },
    // Tight curls
    Groom {
        count: 5400,
        segments: 17,
        length: [64.0, 56.0, 50.0, 54.0, 36.0],
        jitter: 0.25,
        lift: [62.0, 50.0],
        comb: Comb::Outward,
        follow: 0.3,
        gravity: 0.05,
        clump: 0.55,
        clump_power: 1.1,
        frizz: 1.8,
        flyaway: 0.025,
        width: 0.06,
        curl: Some([2.4, 6.5]),
        layer: [0.25, 1.0],
        bumps: 0.25,
        volume_scale: 0.85,
        tangent: false,
        hang: 1.3,
        ..BASE
    },
    // Long straight
    Groom {
        count: 7200,
        segments: 13,
        length: [210.0, 195.0, 205.0, 215.0, 180.0],
        jitter: 0.1,
        lift: [16.0, 6.0],
        comb: Comb::Long,
        gravity: 0.8,
        clump: 0.24,
        frizz: 2.0,
        width: 0.072,
        part: Parting::Natural,
        volume_scale: 0.4,
        hang: 1.15,
        ..BASE
    },
    // Long wavy with side part
    Groom {
        count: 7200,
        segments: 14,
        length: [300.0, 280.0, 295.0, 305.0, 250.0],
        jitter: 0.1,
        lift: [20.0, 6.0],
        comb: Comb::LongSide,
        follow: 0.42,
        gravity: 0.8,
        frizz: 2.4,
        flyaway: 0.014,
        width: 0.072,
        wave: Some([7.0, 105.0]),
        part: Parting::Side,
        volume_scale: 0.5,
        hang: 1.15,
        ..BASE
    },
    // High skin fade with quiff
    Groom {
        count: 9900,
        length: [58.0, 66.0, 7.0, 6.0, 3.0],
        jitter: 0.2,
        lift: [58.0, 14.0],
        comb: Comb::Quiff,
        clump: 0.4,
        frizz: 1.0,
        flyaway: 0.015,
        width: 0.052,
        scalp_tint: 0.88,
        fade_floor: 0.03,
        ..BASE
    },
    // Cornrows with hanging braids
    Groom {
        count: 4700,
        segments: 4,
        length: [20.0, 18.0, 18.0, 18.0, 14.0],
        jitter: 0.25,
        lift: [8.0, 6.0],
        comb: Comb::Braid,
        follow: 0.8,
        clump: 0.2,
        frizz: 0.25,
        flyaway: 0.006,
        width: 0.05,
        scalp_tint: 0.5,
        baby: 0.25,
        braids: Some(Braids {
            rows: 10,
            spread: 1.55,
            start: 1.05,
            period_mm: 9.0,
            half_width_mm: 4.2,
            fibers: 8,
            tail_mm: 125.0,
            band_mm: 4.2,
            loose: false,
        }),
        ..BASE
    },
    // Slicked back into a bun
    Groom {
        count: 6300,
        segments: 9,
        length: [150.0, 165.0, 120.0, 80.0, 70.0],
        jitter: 0.05,
        lift: [10.0, 6.0],
        comb: Comb::Bun,
        follow: 0.75,
        frizz: 0.5,
        flyaway: 0.01,
        width: 0.05,
        layer: [0.35, 1.0],
        scalp_tint: 0.85,
        bun: Some(BunWrap {
            strands: 1200,
            turns: 2.2,
        }),
        ..BASE
    },
    // Afro
    Groom {
        count: 9000,
        segments: 18,
        length: [66.0, 58.0, 54.0, 60.0, 34.0],
        jitter: 0.16,
        lift: [82.0, 78.0],
        comb: Comb::Round,
        follow: 0.35,
        clump: 0.4,
        clump_power: 1.0,
        frizz: 2.2,
        flyaway: 0.03,
        width: 0.062,
        baby: 0.1,
        curl: Some([1.5, 4.2]),
        layer: [0.15, 1.0],
        bumps: 0.12,
        volume_scale: 0.95,
        tangent: false,
        hang: 1.3,
        ..BASE
    },
    // Slicked back, medium length
    Groom {
        count: 9000,
        segments: 10,
        length: [105.0, 118.0, 62.0, 48.0, 20.0],
        jitter: 0.14,
        lift: [20.0, 8.0],
        comb: Comb::Quiff,
        follow: 0.62,
        gravity: 0.4,
        clump: 0.45,
        clump_power: 1.2,
        frizz: 0.8,
        flyaway: 0.012,
        width: 0.058,
        ..BASE
    },
    // Mullet
    Groom {
        count: 8600,
        segments: 11,
        length: [52.0, 40.0, 20.0, 78.0, 118.0],
        jitter: 0.26,
        lift: [36.0, 12.0],
        comb: Comb::Forward,
        follow: 0.38,
        gravity: 0.5,
        clump: 0.42,
        frizz: 1.8,
        flyaway: 0.018,
        width: 0.062,
        bumps: 0.22,
        volume_scale: 0.8,
        fade_floor: 0.35,
        hang: 1.0,
        ..BASE
    },
    // Shoulder-length waves
    Groom {
        count: 7400,
        segments: 15,
        length: [190.0, 175.0, 172.0, 176.0, 140.0],
        jitter: 0.18,
        lift: [24.0, 10.0],
        comb: Comb::CenterPart,
        follow: 0.4,
        gravity: 0.7,
        clump: 0.42,
        clump_power: 1.2,
        frizz: 2.4,
        flyaway: 0.018,
        width: 0.072,
        wave: Some([6.0, 58.0]),
        part: Parting::Center,
        bumps: 0.18,
        volume_scale: 0.55,
        hang: 1.15,
        ..BASE
    },
];
