//! Faces with continuous traits, and their codes.

use face_core::{
    CodeError, Detail, FaceGenerator, Feature, Presentation, Profile, Trait, Variation,
};

const PRESENTATIONS: [Presentation; 3] = [
    Presentation::Masculine,
    Presentation::Feminine,
    Presentation::Neutral,
];

#[test]
fn codes_keep_every_trait() {
    for seed in 0..3000 {
        let age = 16 + (seed % 45) as u8;
        let profile = Profile::new(seed, age, PRESENTATIONS[seed as usize % 3]);
        let code = profile.to_string();
        assert!(code.starts_with("SF3~"));
        assert_eq!(code.parse(), Ok(profile), "{code}");
    }
}

#[test]
fn every_trait_changes_the_code() {
    let profile = Profile::new(7, 30, Presentation::Neutral);
    for &item in Trait::ALL {
        let level = profile.variation().unwrap().get(item);
        let other = profile.with_trait(item, (level + 50) % 100);
        assert_ne!(other.to_string(), profile.to_string(), "{}", item.key());
        let clamped = profile.with_trait(item, 255);
        assert_eq!(clamped.variation().unwrap().get(item), Trait::MAX);
    }
}

#[test]
fn damaged_codes_are_rejected() {
    let code = Profile::new(7, 30, Presentation::Neutral).to_string();
    for (index, letter) in code.char_indices().skip(4) {
        let other = if letter == '1' { "2" } else { "1" };
        let mut damaged = code.clone();
        damaged.replace_range(index..=index, other);
        assert!(damaged.parse::<Profile>().is_err(), "{damaged}");
        assert!(code[..index].parse::<Profile>().is_err());
    }
    assert_eq!("SF3~".parse::<Profile>(), Err(CodeError::Unrecognized));
}

#[test]
fn classic_faces_stay_classic_until_enriched() {
    let classic = Profile::classic(7, 30, Presentation::Masculine);
    assert!(classic.variation().is_none());
    assert_eq!(classic.choices(Feature::Hair).len(), 12);
    // Values of later styles are not available.
    assert_eq!(classic.with(Feature::Hair, 15).get(Feature::Hair), 11);

    let enriched = classic.enriched();
    assert_eq!(enriched.choices(Feature::Hair).len(), 16);
    assert_eq!(enriched.enriched(), enriched);
    for &feature in Feature::ALL {
        assert_eq!(enriched.get(feature), classic.get(feature));
    }
    assert_eq!(
        classic.with_trait(Trait::Moles, 0).variation(),
        Some(&Variation::NEUTRAL)
    );
}

#[test]
fn neutral_traits_leave_the_classic_shape_and_colors() {
    let generator = FaceGenerator::new();
    let classic = Profile::classic(11, 24, Presentation::Neutral);
    let neutral = classic.with_trait(Trait::Moles, 0);
    let [a, b] = [classic, neutral].map(|profile| generator.generate(&profile, Detail::Reduced));
    assert_eq!(a.positions, b.positions);
    for (a, b) in [
        (a.appearance.skin, b.appearance.skin),
        (a.appearance.iris, b.appearance.iris),
        (a.appearance.hair.base, b.appearance.hair.base),
    ] {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9));
    }
}

#[test]
fn extreme_traits_give_sound_geometry() {
    let generator = FaceGenerator::new();
    for level in [0, Trait::MAX] {
        for style in 0..16 {
            let mut profile = Profile::new(style, 60, PRESENTATIONS[style as usize % 3])
                .with(Feature::HairVisible, 1)
                .with(Feature::Hair, style)
                .with(Feature::Beard, style % 8);
            for &item in Trait::ALL {
                profile = profile.with_trait(item, level);
            }
            assert_eq!(profile.get(Feature::Hair), style);
            let face = generator.generate(&profile, Detail::Reduced);
            let finite = |points: &[[f32; 3]]| points.as_flattened().iter().all(|x| x.is_finite());
            assert!(finite(&face.positions) && finite(&face.normals));
            assert!(!face.hair.vertices.is_empty());
            assert!(
                face.hair
                    .vertices
                    .iter()
                    .chain(&face.beard.vertices)
                    .all(|vertex| vertex.position.iter().all(|x| x.is_finite()))
            );
        }
    }
}
