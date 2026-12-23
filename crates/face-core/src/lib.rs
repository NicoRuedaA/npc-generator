//! Deterministic player face generation, independent of any engine or renderer.
//!
//! Ported from the JavaScript `face-generator` project (GPL-2.0-only).

mod accessories;
mod aging;
mod appearance;
mod code;
mod expression;
mod eyes;
mod face;
mod facial_hair;
mod feature;
mod hair;
mod math;
mod mesh;
mod model;
mod outfit;
mod physique;
mod profile;
mod random;
mod variation;

pub use accessories::Hat;
pub use appearance::{Appearance, HairPattern, HairStyle, Pigment, SkinDetail, SkinRegions};
pub use code::{CodeError, STYLE};
pub use expression::{Expression, Gaze};
pub use eyes::{CONTACT_SAMPLES, EyeRig, Eyes, IrisDetail, Sphere};
pub use face::{
    FIELD_COUNT, Face, FaceGenerator, HeadParts, HeadTopology, NEIGHBORS, Neck, Underlay,
    bust_neighbors,
};
pub use feature::Feature;
pub use hair::{HEAD_CENTER, Part, Parting};
pub use math::{cloth_color, srgb_to_linear};
pub use mesh::{Detail, Mesh, REDUCED_FRACTION, StrandMesh, StrandVertex};
pub use model::{Identity, smooth_normals};
pub use outfit::{BUST_SEGMENTS, Bust, Glasses};
pub use physique::{Measure, Physique};
pub use profile::{Kit, MAX_AGE, MIN_AGE, Presentation, Profile, Rgb};
pub use random::{Randomizer, hash_seed};
pub use variation::{Trait, Variation};
