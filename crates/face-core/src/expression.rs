//! What a face expresses and where it looks.

use crate::Profile;
use crate::random::{Randomizer, hash_seed};

/// Facial expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Expression {
    Neutral,
    Alert,
    Soft,
    Focused,
    Smile,
    Angry,
    Sad,
    Tired,
}

impl Expression {
    pub const ALL: [Self; 8] = [
        Self::Neutral,
        Self::Alert,
        Self::Soft,
        Self::Focused,
        Self::Smile,
        Self::Angry,
        Self::Sad,
        Self::Tired,
    ];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Alert => "alert",
            Self::Soft => "soft",
            Self::Focused => "focused",
            Self::Smile => "smile",
            Self::Angry => "angry",
            Self::Sad => "sad",
            Self::Tired => "tired",
        }
    }

    /// The expression a player shows by default, chosen by the seed.
    pub fn of(profile: &Profile) -> Self {
        if profile.variation().is_none() {
            return Self::ALL[profile.seed() as usize % 4];
        }
        let mut random = Randomizer::new(hash_seed(&format!("{}:expression", profile.seed())));
        // Children look at the world in a better mood.
        let chances = match profile.childhood() > 0.3 {
            true => [0.34, 0.08, 0.27, 0.05, 0.23, 0.01, 0.01, 0.01],
            false => [0.3, 0.07, 0.2, 0.13, 0.17, 0.05, 0.03, 0.05],
        };
        let choices: Vec<_> = (0..).zip(chances).collect();
        Self::ALL[random.weighted(&choices) as usize]
    }

    /// Movements of the head model and their strength.
    pub(crate) fn presets(self, varied: bool) -> &'static [(&'static str, f64)] {
        if !varied {
            return self.classic_presets();
        }
        match self {
            Self::Neutral => &[],
            Self::Alert => &[("surprise", 0.6)],
            Self::Soft => &[("happy", 0.42)],
            Self::Focused => &[("squint", 0.8), ("snarl", 0.06)],
            Self::Smile => &[("smile", 0.56), ("happy", 0.3), ("squint", 0.2)],
            Self::Angry => &[("snarl", 0.42), ("squint", 0.65), ("surprise", -0.3)],
            Self::Sad => &[("cornersDown", 1.6), ("squint", 0.08)],
            Self::Tired => &[("surprise", -0.55), ("cornersDown", 0.45)],
        }
    }

    /// Those of the original project, and of the later expressions.
    fn classic_presets(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Neutral => &[],
            Self::Alert => &[("surprise", 0.35)],
            Self::Soft => &[("happy", 0.24)],
            Self::Focused => &[("squint", 0.42)],
            Self::Smile => &[("smile", 0.5), ("happy", 0.22), ("squint", 0.12)],
            Self::Angry => &[("snarl", 0.3), ("squint", 0.5), ("surprise", -0.25)],
            Self::Sad => &[("cornersDown", 1.15), ("squint", 0.08)],
            Self::Tired => &[("surprise", -0.45), ("cornersDown", 0.12)],
        }
    }

    /// Rise of the inner and outer half of the brows (mm).
    pub(crate) fn brows(self) -> [f64; 2] {
        match self {
            Self::Alert => [2.6, 3.2],
            Self::Angry => [-5.0, 1.4],
            Self::Sad => [6.5, -3.4],
            Self::Tired => [0.4, -2.8],
            Self::Focused => [-3.2, -0.6],
            _ => [0.0, 0.0],
        }
    }

    /// How much further than at rest the upper and the lower lid are from the
    /// middle of the iris (mm). Muscles around the eye push both together.
    pub(crate) fn lids(self) -> [f64; 2] {
        match self {
            Self::Neutral => [0.0, 0.0],
            Self::Alert => [1.0, 0.0],
            Self::Soft => [-0.2, -0.3],
            Self::Focused => [-0.9, -1.0],
            Self::Smile => [-0.6, -0.9],
            Self::Angry => [-1.1, -0.9],
            Self::Sad => [-0.9, -0.1],
            Self::Tired => [-2.5, -0.2],
        }
    }

    /// How much higher the corners of the mouth are than at rest (mm).
    pub(crate) fn corners(self) -> f64 {
        match self {
            Self::Neutral | Self::Alert => 0.0,
            Self::Soft => 1.9,
            Self::Focused => -0.4,
            Self::Smile => 4.6,
            Self::Angry => -1.4,
            Self::Sad => -3.4,
            Self::Tired => -1.0,
        }
    }

    /// How far the cheeks rise, compared with a smile.
    pub(crate) fn cheeks(self) -> f64 {
        match self {
            Self::Smile => 1.0,
            Self::Soft => 0.45,
            _ => 0.0,
        }
    }

    /// How deep the skin of forehead, brows, eyes and cheeks folds at an age:
    /// the muscles press it together, and with time some of it stays.
    pub fn wrinkles(self, age: f64) -> [f64; 4] {
        let pressed = match self {
            Self::Neutral => [0.0, 0.0, 0.0, 0.0],
            Self::Alert => [1.0, 0.0, 0.0, 0.0],
            Self::Soft => [0.0, 0.0, 0.3, 0.35],
            Self::Focused => [0.05, 0.75, 0.5, 0.05],
            Self::Smile => [0.0, 0.0, 1.0, 0.9],
            Self::Angry => [0.0, 1.1, 0.5, 0.4],
            Self::Sad => [0.7, 0.45, 0.1, 0.4],
            Self::Tired => [0.25, 0.0, 0.1, 0.2],
        };
        let old = ((age - 24.0) / 44.0).clamp(0.0, 1.3);
        let late = ((age - 60.0) / 20.0).clamp(0.0, 1.25);
        let stays = [0.62, 0.5, 0.7, 0.6].map(|most| most * old * (1.0 + 0.9 * late));
        let depth = 0.38 + 0.62 * old.sqrt();
        [0, 1, 2, 3].map(|k| (stays[k] + depth * pressed[k]).min(1.25 + 0.9 * late))
    }

    /// Whether the lips part.
    pub fn opens_mouth(self) -> bool {
        matches!(self, Self::Alert | Self::Smile)
    }
}

/// Where the eyes look, seen by the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Gaze {
    #[default]
    Ahead,
    Left,
    Right,
    Up,
    Down,
}

impl Gaze {
    pub const ALL: [Self; 5] = [Self::Ahead, Self::Left, Self::Right, Self::Up, Self::Down];

    /// Stable textual key.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ahead => "ahead",
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// Where a player looks by default, chosen by the seed.
    pub fn of(profile: &Profile) -> Self {
        if profile.variation().is_none() {
            return Self::Ahead;
        }
        let mut random = Randomizer::new(hash_seed(&format!("{}:gaze", profile.seed())));
        let choices = [(0, 0.86), (1, 0.07), (2, 0.07)];
        Self::ALL[random.weighted(&choices) as usize]
    }

    /// Turn of the eyeballs to the side (positive x) and up, in degrees.
    pub(crate) fn angles(self) -> [f64; 2] {
        match self {
            Self::Ahead => [0.0, 0.0],
            Self::Left => [19.0, 0.0],
            Self::Right => [-19.0, 0.0],
            Self::Up => [0.0, 7.0],
            Self::Down => [0.0, -8.0],
        }
    }
}
