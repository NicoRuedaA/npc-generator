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
        let chances = [0.3, 0.07, 0.2, 0.13, 0.17, 0.05, 0.03, 0.05];
        let choices: Vec<_> = (0..).zip(chances).collect();
        Self::ALL[random.weighted(&choices) as usize]
    }

    /// Movements of the head model and their strength.
    pub(crate) fn presets(self) -> &'static [(&'static str, f64)] {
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
            Self::Angry => [-3.4, 0.8],
            Self::Sad => [5.5, -2.8],
            Self::Tired => [-0.6, -2.0],
            Self::Focused => [-1.2, 0.0],
            _ => [0.0, 0.0],
        }
    }

    /// How far the upper lids drop (mm).
    pub(crate) fn lids(self) -> f64 {
        match self {
            Self::Tired => 2.3,
            _ => 0.0,
        }
    }

    /// Whether the lips part.
    pub(crate) fn opens_mouth(self) -> bool {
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
