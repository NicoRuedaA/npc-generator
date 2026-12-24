//! The statistical head model: turns a [`Profile`] into head vertices.
//!
//! The data derives from Google's GNM Head v3.0 (Apache-2.0, see `data/LICENSE-GNM.txt`).

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::appearance::LidCrease;
use crate::math::{Vec3, narrow, normalize, smoothstep, sub, wide};
use crate::profile::Edition;
use crate::random::{Randomizer, hash_seed};
use crate::{Expression, Feature, Presentation, Profile, Trait};

const METADATA: &str = include_str!("../data/gnm-player-generator.json");
const PAYLOAD: &[u8] = include_bytes!("../data/gnm-player-generator.bin");
/// More expressions of the same model; see `tools/build_expressions.py`.
const EXPRESSIONS: &[u8] = include_bytes!("../data/gnm-expressions.bin");
/// The head shapes after the first ones; see `tools/build_identities.py`.
const IDENTITIES: &[u8] = include_bytes!("../data/gnm-identities.bin");
/// How a head differs at 10 years; see `tools/build_childhood.py`.
const CHILDHOOD: &[u8] = include_bytes!("../data/childhood.bin");
/// Up to [`THICKEST`], a byte per render vertex; see `tools/build_thickness.py`.
pub(crate) const THICKNESS: &[u8] = include_bytes!("../data/gnm-thickness.bin");
pub(crate) const THICKEST: f32 = 0.03;
const HEAD: &[u8] = include_bytes!("../data/gnm-official-head-render.glb");

/// Standard deviation of the noise around each label's target.
const TARGET_TAU: f64 = 0.3;
const TARGET_LIMIT: f64 = 2.0;
const PRIOR_LIMIT: f64 = 3.0;
/// Largest z-score of a measured feature in `SF4` faces.
const MEASURE_LIMIT: f64 = 1.9;

type Targets = &'static [(&'static str, f64)];

/// Target z-scores of measured features per label value.
fn label_targets(feature: Feature, value: u32) -> Targets {
    let table: &[Targets] = match feature {
        Feature::Head => &[
            &[],
            &[("faceWidth", 1.3), ("jawWidth", 0.6)],
            &[("faceHeight", 1.3), ("faceWidth", -0.5)],
            &[("jawWidth", 1.3), ("chinWidth", 1.0)],
            &[("faceWidth", 0.9), ("faceHeight", -0.9), ("chinWidth", 0.4)],
            &[("jawWidth", -1.3), ("chinWidth", -1.1), ("faceWidth", 0.4)],
        ],
        Feature::Eyes => &[
            &[("eyeWidth", 0.8), ("eyeOpening", -0.4)],
            &[("eyeOpening", 1.4), ("eyeWidth", -0.3)],
            &[("eyeDepth", 1.4)],
            &[("eyeOpening", -1.4)],
            &[("canthalTilt", 1.4)],
            &[("canthalTilt", -1.4)],
        ],
        Feature::Nose => &[
            &[],
            &[("noseWidth", 1.4)],
            &[("noseWidth", -1.4)],
            &[("noseLength", -1.4)],
            &[("noseLength", 1.4)],
            &[("bridgeHeight", 1.3), ("noseProjection", 0.8)],
            &[("noseWidth", 0.7), ("noseProjection", 0.3)],
            &[("bridgeHeight", -1.4), ("noseProjection", -0.6)],
        ],
        Feature::Mouth => &[
            &[],
            &[("mouthWidth", 1.4)],
            &[("mouthWidth", -1.4)],
            &[("lipThickness", 1.4)],
            &[("lipThickness", -1.4)],
            &[("mouthCornerLift", 1.4)],
            &[("mouthCornerLift", -1.4)],
        ],
        Feature::EarShape => &[
            &[],
            &[("earHeight", -1.4)],
            &[("earHeight", 1.4)],
            &[("earProjection", 1.6)],
        ],
        Feature::Jaw => &[
            &[("jawWidth", -1.6)],
            &[("jawWidth", -0.8)],
            &[],
            &[("jawWidth", 0.8)],
            &[("jawWidth", 1.6)],
            &[("chinWidth", 0.9), ("jawWidth", 0.4)],
        ],
        Feature::FaceProportion => &[
            &[("faceHeight", -1.4)],
            &[("faceHeight", -0.7)],
            &[],
            &[("faceHeight", 0.7)],
            &[("faceHeight", 1.4)],
            &[("foreheadHeight", 1.5)],
        ],
        _ => &[],
    };
    table.get(value as usize).copied().unwrap_or(&[])
}

/// Typical differences between the faces of men and women, as z-scores.
/// Move every proportion away from the average, differently for each face.
fn distinguish(profile: &Profile, targets: &mut Vec<Target>) {
    // Feature, spread, and shift that opens the eyes of most faces.
    const SPREADS: [(&str, f64, f64); 17] = [
        ("faceWidth", 0.7, 0.0),
        ("jawWidth", 0.7, 0.0),
        ("chinWidth", 1.1, 0.0),
        ("faceHeight", 0.9, 0.0),
        ("foreheadHeight", 1.1, 0.0),
        ("noseLength", 1.4, 0.0),
        ("noseWidth", 1.4, 0.0),
        ("noseProjection", 1.4, 0.0),
        ("bridgeHeight", 1.5, 0.0),
        ("mouthWidth", 1.3, 0.0),
        ("lipThickness", 1.4, 0.0),
        ("eyeWidth", 1.1, 0.0),
        ("eyeOpening", 0.9, 1.1),
        ("canthalTilt", 1.3, 0.0),
        ("eyeDepth", 1.2, 0.0),
        ("browHeight", 1.1, 0.0),
        ("earProjection", 0.4, 0.0),
    ];
    let amount = profile
        .variation()
        .map_or(0.0, |variation| variation.amount(Trait::Distinctiveness));
    if amount == 0.0 {
        return;
    }
    for (feature, spread, shift) in SPREADS {
        let source = format!("distinctiveness:{}:{feature}", profile.seed());
        let draw = normal(&mut Randomizer::new(hash_seed(&source)));
        let z = (draw * spread + shift) * amount;
        if let Some(target) = targets.iter_mut().find(|t| t.feature == feature) {
            target.value = (target.value + z).clamp(-TARGET_LIMIT, TARGET_LIMIT);
        } else {
            targets.push(Target {
                feature,
                value: z,
                added: true,
                sources: source,
            });
        }
    }
}

fn presentation_targets(presentation: Presentation) -> Targets {
    match presentation {
        Presentation::Masculine => &[
            ("jawWidth", 0.55),
            ("chinWidth", 0.6),
            ("faceHeight", 0.3),
            ("eyeDepth", 0.8),
            ("browHeight", -0.6),
            ("noseWidth", 0.25),
            ("noseProjection", 0.2),
            ("eyeOpening", -0.3),
        ],
        Presentation::Feminine => &[
            ("faceWidth", -0.35),
            ("jawWidth", -0.85),
            ("chinWidth", -0.9),
            ("faceHeight", -0.45),
            ("eyeDepth", -0.9),
            ("browHeight", 0.7),
            ("lipThickness", 0.7),
            ("noseWidth", -0.6),
            ("noseProjection", -0.35),
            ("noseLength", -0.4),
            ("eyeOpening", 0.6),
            ("earHeight", -0.5),
        ],
        Presentation::Neutral => &[],
    }
}

/// Conditioned coefficients of the head model.
#[derive(Clone, Debug)]
pub struct Identity {
    pub coefficients: Vec<f64>,
    pub feature_weights: Vec<f64>,
    /// Strength of the later head shapes; empty before `SF4`.
    more: Vec<f64>,
}

struct Target {
    feature: &'static str,
    value: f64,
    /// Added to the natural value of the face instead of replacing it.
    added: bool,
    sources: String,
}

pub(crate) struct Part {
    pub name: String,
    /// Render-vertex triangles.
    pub indices: Vec<u32>,
}

/// Head mesh as authored: render vertices split at texture seams.
pub(crate) struct HeadMesh {
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Model vertex of each render vertex.
    pub sources: Vec<u32>,
    pub parts: Vec<Part>,
}

pub(crate) struct Field {
    offset: usize,
    pub min: f64,
    pub max: f64,
}

pub(crate) struct Anchors {
    pub ear_center_z: f64,
    pub ear_top: f64,
    pub forehead_top: f64,
}

pub(crate) struct Model {
    pub vertex_count: usize,
    prior_count: usize,
    head_count: usize,
    scales: Vec<f64>,
    vectors: Vec<i16>,
    /// Head shapes after the first `prior_count`, for `SF4` faces.
    more_scales: Vec<f64>,
    pub field_data: Vec<u8>,
    pub fields: Vec<Field>,
    field_index: HashMap<String, usize>,
    gradients: Vec<f64>,
    features: HashMap<String, usize>,
    presets: HashMap<String, usize>,
    landmarks: Vec<[(usize, f64); 3]>,
    fixed: HashMap<String, usize>,
    pub anchors: Anchors,
    pub head: HeadMesh,
    /// Average head, per model vertex.
    pub template: Vec<[f32; 3]>,
    /// What takes every vertex from a head at 25 to one at 10 years (m).
    childhood: Vec<Vec3>,
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("head metadata number")
}

fn index(value: &Value) -> usize {
    value.as_u64().expect("head metadata index") as usize
}

fn list(value: &Value) -> &[Value] {
    value.as_array().expect("head metadata list")
}

fn key(value: &Value) -> String {
    value["key"].as_str().expect("head metadata key").to_owned()
}

fn words<const N: usize, T>(bytes: &[u8], read: impl Fn([u8; N]) -> T) -> Vec<T> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|chunk| read(*chunk))
        .collect()
}

fn triples<T: Copy>(values: &[T]) -> Vec<[T; 3]> {
    values.as_chunks::<3>().0.to_vec()
}

fn load_head() -> HeadMesh {
    let word = |offset: usize| {
        u32::from_le_bytes(HEAD[offset..offset + 4].try_into().expect("head header")) as usize
    };
    let json_length = word(12);
    let json: Value = serde_json::from_slice(&HEAD[20..20 + json_length]).expect("head JSON");
    let binary = &HEAD[20 + json_length + 8..];
    let bytes = |accessor: &Value, item_size: usize| {
        let accessor = &json["accessors"][index(accessor)];
        let view = &json["bufferViews"][index(&accessor["bufferView"])];
        let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        (
            &binary[offset..offset + index(&accessor["count"]) * item_size],
            accessor.clone(),
        )
    };
    let mut head = HeadMesh {
        positions: Vec::new(),
        uvs: Vec::new(),
        sources: Vec::new(),
        parts: Vec::new(),
    };
    for primitive in list(&json["meshes"][0]["primitives"]) {
        let base = head.positions.len() as u32;
        let positions = words(
            bytes(&primitive["attributes"]["POSITION"], 12).0,
            f32::from_le_bytes,
        );
        let uvs = words(
            bytes(&primitive["attributes"]["TEXCOORD_0"], 8).0,
            f32::from_le_bytes,
        );
        head.positions.extend(triples(&positions));
        head.uvs.extend_from_slice(uvs.as_chunks::<2>().0);
        let extras = &primitive["extras"];
        head.sources.extend(words(
            bytes(&extras["sourceVertexIndicesAccessor"], 4).0,
            u32::from_le_bytes,
        ));
        const UNSIGNED_SHORT: u64 = 5123;
        let component = &json["accessors"][index(&primitive["indices"])]["componentType"];
        let indices: Vec<u32> = if component.as_u64() == Some(UNSIGNED_SHORT) {
            words(bytes(&primitive["indices"], 2).0, |b| {
                u16::from_le_bytes(b).into()
            })
        } else {
            words(bytes(&primitive["indices"], 4).0, u32::from_le_bytes)
        };
        head.parts.push(Part {
            name: extras["componentName"]
                .as_str()
                .expect("head part name")
                .to_owned(),
            indices: indices.into_iter().map(|vertex| vertex + base).collect(),
        });
    }
    head
}

impl Model {
    /// Parse the embedded data. It is fixed at build time, so malformed data is a packaging bug.
    pub fn load() -> Self {
        let metadata: Value = serde_json::from_str(METADATA).expect("head metadata");
        assert_eq!(&PAYLOAD[..8], b"SFGNMPL1", "head payload format");
        let header = words(&PAYLOAD[8..60], u32::from_le_bytes);
        let [
            _,
            _,
            vertex_count,
            prior_count,
            feature_count,
            expression_count,
            ..,
        ] = header[..]
            .iter()
            .map(|&value| value as usize)
            .collect::<Vec<_>>()[..]
        else {
            panic!("head payload header");
        };
        let (scale_offset, vector_offset) = (header[7] as usize, header[8] as usize);
        let (vector_bytes, field_offset) = (header[9] as usize, header[10] as usize);
        let vector_count = prior_count + feature_count + expression_count;

        let keyed = |name: &str, position: &dyn Fn(usize, &Value) -> usize| {
            list(&metadata[name])
                .iter()
                .enumerate()
                .map(|(row, item)| (key(item), position(row, item)))
                .collect::<HashMap<_, _>>()
        };
        let head = load_head();
        let mut template = vec![[0.0; 3]; vertex_count];
        // Reversed so the first render vertex of each model vertex wins.
        for (vertex, &source) in head.sources.iter().enumerate().rev() {
            template[source as usize] = head.positions[vertex];
        }
        let anchor = |name: &str| number(&metadata["fieldAnchors"][name]) / 1000.0;
        let mut scales: Vec<f64> = words(
            &PAYLOAD[scale_offset..scale_offset + vector_count * 4],
            |bytes| f32::from_le_bytes(bytes).into(),
        );
        let mut vectors = words(
            &PAYLOAD[vector_offset..vector_offset + vector_bytes],
            i16::from_le_bytes,
        );
        let mut presets = keyed("expressionPresets", &|_, item| index(&item["vectorIndex"]));
        let more = EXPRESSIONS[4..].chunks_exact(4 + vertex_count * 6);
        for (name, chunk) in ["smile", "cornersDown", "snarl"].into_iter().zip(more) {
            presets.insert(name.to_owned(), scales.len());
            let (scale, values) = chunk.split_at(4);
            scales.push(f32::from_le_bytes(scale.try_into().expect("four bytes")).into());
            vectors.extend(words(values, i16::from_le_bytes));
        }
        let head_count = index(&metadata["dimensions"]["headIdentityCount"]);
        let more_count = head_count - prior_count;
        let size = 8 + more_count * (4 + vertex_count * 3);
        assert_eq!(IDENTITIES.len(), size, "head shapes");
        Self {
            vertex_count,
            prior_count,
            more_scales: words(&IDENTITIES[8..8 + more_count * 4], |bytes| {
                f32::from_le_bytes(bytes).into()
            }),
            head_count,
            scales,
            vectors,
            field_data: PAYLOAD[field_offset..].to_vec(),
            fields: list(&metadata["fields"])
                .iter()
                .enumerate()
                .map(|(row, field)| Field {
                    offset: row * vertex_count,
                    min: number(&field["min"]),
                    max: number(&field["max"]),
                })
                .collect(),
            field_index: keyed("fields", &|row, _| row),
            gradients: list(&metadata["features"])
                .iter()
                .flat_map(|feature| list(&feature["normalizedGradient"]))
                .map(|value| f64::from(number(value) as f32))
                .collect(),
            features: keyed("features", &|row, _| row),
            presets,
            landmarks: list(&metadata["landmarks"]["definitions"])
                .iter()
                .map(|row| [0, 1, 2].map(|k| (index(&row[k * 2]), number(&row[k * 2 + 1]))))
                .collect(),
            fixed: metadata["fixedVertices"]
                .as_object()
                .expect("fixed vertices")
                .iter()
                .map(|(name, vertex)| (name.clone(), index(vertex)))
                .collect(),
            anchors: Anchors {
                ear_center_z: anchor("earCenterZmm"),
                ear_top: anchor("earTopMm"),
                forehead_top: anchor("foreheadTopMm"),
            },
            head,
            template,
            childhood: {
                assert_eq!(&CHILDHOOD[..8], b"SFCHLD01", "childhood format");
                assert_eq!(CHILDHOOD.len(), 16 + vertex_count * 6, "childhood size");
                let step = f32::from_le_bytes([12, 13, 14, 15].map(|k| CHILDHOOD[k]));
                let steps = words(&CHILDHOOD[16..], i16::from_le_bytes);
                let steps = steps.as_chunks::<3>().0.iter();
                steps
                    .map(|by| by.map(|by| f64::from(by) * f64::from(step)))
                    .collect()
            },
        }
    }

    pub fn fixed_vertex(&self, name: &str) -> usize {
        self.fixed[name]
    }

    /// Value of an appearance field at a model vertex.
    pub fn field(&self, name: &str, vertex: usize) -> f64 {
        let field = &self.fields[self.field_index[name]];
        let raw = f64::from(self.field_data[field.offset + vertex]);
        field.min + raw / 255.0 * (field.max - field.min)
    }

    /// Point of an eyeball in front of its pupil.
    fn pupil(&self, name: &str) -> usize {
        let part = self.head.parts.iter().find(|part| part.name == name);
        let vertices = &part.expect("eyeball").indices;
        let sources = vertices.iter().map(|&v| self.head.sources[v as usize]);
        sources
            .map(|vertex| vertex as usize)
            .max_by(|&a, &b| self.template[a][2].total_cmp(&self.template[b][2]))
            .expect("eyeballs have points")
    }

    /// The 68 standard facial landmarks, in meters.
    pub fn landmarks(&self, positions: &[Vec3]) -> Vec<Vec3> {
        self.landmarks
            .iter()
            .map(|corners| {
                [0, 1, 2].map(|axis| {
                    corners
                        .iter()
                        .map(|&(vertex, weight)| weight * positions[vertex][axis])
                        .sum()
                })
            })
            .collect()
    }

    fn gradient(&self, feature: usize) -> &[f64] {
        &self.gradients[feature * self.head_count..][..self.head_count]
    }

    /// Stable random head conditioned on the label targets (Matheron's rule).
    fn condition(&self, profile: &Profile, targets: &[Target]) -> Identity {
        let seed = profile.seed();
        let mut random = Randomizer::new(hash_seed(&format!("gnm-player:base:{seed}")));
        let mut coefficients: Vec<f64> = (0..self.prior_count)
            .map(|_| normal(&mut random).clamp(-PRIOR_LIMIT, PRIOR_LIMIT))
            .collect();
        if profile.edition >= Edition::Broad {
            // The first shapes stay the same as in a face without the others.
            let mut random = Randomizer::new(hash_seed(&format!("gnm-player:more:{seed}")));
            let more = (self.prior_count..self.head_count)
                .map(|_| normal(&mut random).clamp(-PRIOR_LIMIT, PRIOR_LIMIT));
            coefficients.extend(more);
        }
        let prior = coefficients.clone();
        coefficients.resize(self.head_count, 0.0);

        let active: Vec<usize> = targets.iter().map(|t| self.features[t.feature]).collect();
        let product = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let gram: Vec<Vec<f64>> = active
            .iter()
            .enumerate()
            .map(|(row, &a)| {
                let entry = |(column, &b): (usize, &usize)| {
                    let noise = if row == column {
                        TARGET_TAU * TARGET_TAU
                    } else {
                        0.0
                    };
                    product(self.gradient(a), self.gradient(b)) + noise
                };
                active.iter().enumerate().map(entry).collect()
            })
            .collect();
        let rhs: Vec<f64> = targets
            .iter()
            .zip(&active)
            .map(|(target, &a)| {
                let text = format!("gnm-player:target:{}:{}", target.feature, target.sources);
                let noise = normal(&mut Randomizer::new(hash_seed(&text)));
                let natural = product(self.gradient(a), &prior);
                if target.added {
                    let limit = natural.abs().max(TARGET_LIMIT);
                    return (natural + target.value).clamp(-limit, limit) - natural;
                }
                target.value + TARGET_TAU * noise - natural
            })
            .collect();
        let mut feature_weights = vec![0.0; self.features.len()];
        for (weight, &a) in solve(gram, rhs).into_iter().zip(&active) {
            feature_weights[a] = weight;
            for (coefficient, gradient) in coefficients.iter_mut().zip(self.gradient(a)) {
                *coefficient += weight * gradient;
            }
        }
        if profile.edition >= Edition::Broad {
            // Chance and labels may add up to measures that hardly anyone has.
            for _ in 0..4 {
                for (row, weight) in feature_weights.iter_mut().enumerate() {
                    let gradient = self.gradient(row);
                    let measure = product(gradient, &coefficients);
                    let excess = measure - measure.clamp(-MEASURE_LIMIT, MEASURE_LIMIT);
                    if excess != 0.0 {
                        let step = excess / product(gradient, gradient);
                        *weight -= step;
                        for (coefficient, slope) in coefficients.iter_mut().zip(gradient) {
                            *coefficient -= step * slope;
                        }
                    }
                }
            }
        }
        Identity {
            coefficients,
            feature_weights,
            more: prior.get(self.prior_count..).unwrap_or(&[]).to_vec(),
        }
    }

    /// Broad head identity plus one conditioned variant per locally edited region.
    fn identities(&self, profile: &Profile) -> (Identity, Vec<(Feature, Identity)>) {
        let build = |local: Option<Feature>| {
            let mut targets: Vec<Target> = Vec::new();
            let global = [Feature::Head, Feature::Jaw, Feature::FaceProportion];
            let labels = global.into_iter().chain(local).map(|trait_| {
                let value = profile.get(trait_);
                let source = format!("{}:{value}", trait_.key());
                (source, label_targets(trait_, value), 1.0)
            });
            let presentation = profile.variation().map(|_| {
                let presentation = profile.presentation();
                let source = format!("presentation:{presentation:?}");
                let grown = profile.maturity();
                (source, presentation_targets(presentation), grown)
            });
            for (source, targets_, share) in labels.chain(presentation) {
                for &(feature, z) in targets_ {
                    let z = z * share;
                    if let Some(target) = targets.iter_mut().find(|t| t.feature == feature) {
                        target.value = (target.value + z).clamp(-TARGET_LIMIT, TARGET_LIMIT);
                        target.sources = format!("{},{source}", target.sources);
                    } else {
                        let sources = source.clone();
                        targets.push(Target {
                            feature,
                            value: z,
                            added: false,
                            sources,
                        });
                    }
                }
            }
            distinguish(profile, &mut targets);
            self.condition(profile, &targets)
        };
        let local = [
            Feature::Eyes,
            Feature::Nose,
            Feature::Mouth,
            Feature::EarShape,
        ]
        .into_iter()
        .filter(|&feature| !label_targets(feature, profile.get(feature)).is_empty())
        .map(|feature| (feature, build(Some(feature))))
        .collect();
        (build(None), local)
    }

    #[cfg(test)]
    pub fn identity(&self, profile: &Profile) -> Identity {
        self.identities(profile).0
    }

    fn add_vector(&self, positions: &mut [Vec3], vector: usize, coefficient: f64) {
        if coefficient == 0.0 {
            return;
        }
        let factor = coefficient * self.scales[vector];
        let size = self.vertex_count * 3;
        let deltas = self.vectors[vector * size..][..size].as_chunks::<3>().0;
        for (position, delta) in positions.iter_mut().zip(deltas) {
            for axis in 0..3 {
                position[axis] += factor * f64::from(delta[axis]);
            }
        }
    }

    fn reconstruct(&self, identity: &Identity) -> Vec<Vec3> {
        let mut positions: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        for k in 0..self.prior_count {
            self.add_vector(&mut positions, k, identity.coefficients[k]);
        }
        let deltas = &IDENTITIES[8 + self.more_scales.len() * 4..];
        let shapes = deltas.chunks_exact(self.vertex_count * 3);
        for ((weight, scale), shape) in identity.more.iter().zip(&self.more_scales).zip(shapes) {
            let factor = weight * scale;
            for (position, delta) in positions.iter_mut().zip(shape.as_chunks::<3>().0) {
                for axis in 0..3 {
                    position[axis] += factor * f64::from(delta[axis] as i8);
                }
            }
        }
        for (feature, &weight) in identity.feature_weights.iter().enumerate() {
            self.add_vector(&mut positions, self.prior_count + feature, weight);
        }
        positions
    }

    /// The head of a child in the place of that of the adult it will be.
    fn grow_younger(&self, profile: &Profile, positions: &mut [Vec3]) {
        let amount = profile.childhood();
        if amount == 0.0 {
            return;
        }
        // What tells people apart grows with them.
        let own = 1.0 - 0.35 * amount.min(1.0);
        for ((position, &usual), change) in
            (positions.iter_mut().zip(&self.template)).zip(&self.childhood)
        {
            for axis in 0..3 {
                let middle = f64::from(usual[axis]);
                position[axis] = middle + (position[axis] - middle) * own + amount * change[axis];
            }
        }
    }

    /// Head vertices in meters, per model vertex.
    pub fn positions(&self, profile: &Profile, expression: Expression) -> Vec<Vec3> {
        let (identity, local) = self.identities(profile);
        let base = self.reconstruct(&identity);
        let mut positions = base.clone();
        for (feature, identity) in local {
            let edited = self.reconstruct(&identity);
            for vertex in 0..self.vertex_count {
                let mask = local_mask(feature, wide(self.template[vertex]));
                if mask != 0.0 {
                    for axis in 0..3 {
                        positions[vertex][axis] +=
                            mask * (edited[vertex][axis] - base[vertex][axis]);
                    }
                }
            }
        }
        self.grow_younger(profile, &mut positions);
        let still = self.landmarks(&positions);
        for &(preset, weight) in expression.presets(profile.variation().is_some()) {
            self.add_vector(&mut positions, self.presets[preset], weight);
        }
        if profile.variation().is_some() {
            let moved = self.landmarks(&positions).into_iter().zip(still);
            let moved: Vec<Vec3> = moved.map(|(now, still)| sub(now, still)).collect();
            let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
            let landmarks = self.landmarks(&template);
            crate::aging::reshape(profile, &template, &landmarks, &mut positions);
            crate::aging::move_brows(expression.brows(), &landmarks, &template, &mut positions);
            let lid = LidCrease::of(profile);
            crate::aging::fold_lids(&lid, &landmarks, &template, &mut positions);
            crate::aging::raise_cheeks(expression.cheeks(), &landmarks, &template, &mut positions);
            crate::aging::settle(
                expression,
                (profile.age(), profile.childhood()),
                &moved,
                |points| self.landmarks(points),
                ["right_eye", "left_eye"].map(|name| self.pupil(name)),
                [&landmarks, &template],
                &mut positions,
            );
            if profile.edition >= Edition::Broad {
                // A smile may stretch the mouth further.
                let most = match expression {
                    Expression::Smile => 1.3,
                    _ => 1.12,
                };
                let own = self.landmarks(&positions);
                crate::aging::limit_mouth(most, &own, &landmarks, &template, &mut positions);
            }
            if expression == Expression::Smile {
                self.hide_lower_teeth(&mut positions);
            }
            if expression.opens_mouth() {
                self.even_teeth(&template, &mut positions);
            } else {
                self.close_mouth(&template, &landmarks, &mut positions);
            }
        }
        positions
    }
}

impl Model {
    /// The lids go up and down with the eyes.
    pub fn follow_gaze(&self, up: f64, positions: &mut [Vec3]) {
        let template: Vec<Vec3> = self.template.iter().map(|&p| wide(p)).collect();
        let landmarks = self.landmarks(&template);
        let drop = -up * if up < 0.0 { 0.2 } else { 0.1 };
        crate::aging::drop_lids([drop; 2], &landmarks, &template, positions);
        crate::aging::move_lower_lids([up * 0.05; 2], &landmarks, &template, positions);
    }

    /// A smile shows the upper teeth; the lower ones stay behind the lip.
    fn hide_lower_teeth(&self, positions: &mut [Vec3]) {
        let parts = self.head.parts.iter();
        let lower: HashSet<u32> = parts
            .filter(|part| part.name == "lower_teeth_and_gums")
            .flat_map(|part| &part.indices)
            .map(|&vertex| self.head.sources[vertex as usize])
            .collect();
        for vertex in lower {
            let position = &mut positions[vertex as usize];
            position[1] -= 0.0055;
            position[2] -= 0.003;
        }
    }

    /// Let the upper teeth end on one gentle curve instead of in steps.
    fn even_teeth(&self, template: &[Vec3], positions: &mut [Vec3]) {
        // Outer edge (m) of every tooth, from the middle, and how much
        // higher than the first one it ends.
        const TEETH: [[f64; 2]; 6] = [
            [0.0084, 0.0],
            [0.0146, 0.000_5],
            [0.0204, 0.000_3],
            [0.0239, 0.001],
            [0.0274, 0.001_5],
            [0.0309, 0.002],
        ];
        let parts = self.head.parts.iter();
        let upper: HashSet<usize> = parts
            .filter(|part| part.name == "upper_teeth_and_gums")
            .flat_map(|part| &part.indices)
            .map(|&vertex| self.head.sources[vertex as usize] as usize)
            .filter(|&vertex| self.field("teeth", vertex) > 0.5)
            .collect();
        let tooth = |[x, _, _]: Vec3| {
            let index = TEETH.iter().position(|[edge, _]| x.abs() < *edge)?;
            Some((index, usize::from(x > 0.0)))
        };
        let mut ends = [[[f64::MAX, f64::MIN]; 2]; TEETH.len()];
        for &vertex in &upper {
            if let Some((index, side)) = tooth(template[vertex]) {
                let [low, high] = &mut ends[index][side];
                *low = low.min(template[vertex][1]);
                *high = high.max(template[vertex][1]);
            }
        }
        let first = ends[0][0][0].min(ends[0][1][0]);
        for &vertex in &upper {
            let Some((index, side)) = tooth(template[vertex]) else {
                continue;
            };
            let [low, high] = ends[index][side];
            let missing = (low - first - TEETH[index][1]).clamp(-0.001_5, 0.002_5);
            // The neck of the tooth stays in the gum.
            let depth = (high - template[vertex][1]) / (high - low).max(1e-6);
            positions[vertex][1] -= missing * depth.clamp(0.0, 1.0);
        }
    }

    /// Bring the lips together where the shape of the face leaves them apart.
    fn close_mouth(&self, template: &[Vec3], landmarks: &[Vec3], positions: &mut [Vec3]) {
        // Closed lips press on the teeth, which would show through them.
        for (vertex, position) in positions.iter_mut().enumerate() {
            position[2] -= 0.0055 * self.field("teeth", vertex);
        }
        // Pairs of points on the inner edges of the lips, from side to side.
        const PAIRS: [[usize; 2]; 3] = [[61, 67], [62, 66], [63, 65]];
        const REST: f64 = 0.000_1;
        let knots: [Vec3; 5] = [[48, 48], [61, 67], [62, 66], [63, 65], [54, 54]].map(|[a, b]| {
            let (a, b) = (landmarks[a], landmarks[b]);
            crate::math::lerp3(a, b, 0.5)
        });
        // Nor may the inside of one lip come out through the other.
        for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
            let Some(next) = knots.iter().position(|knot| x < knot[0]).filter(|&k| k > 0) else {
                continue;
            };
            let (left, right) = (knots[next - 1], knots[next]);
            let line = crate::math::lerp3(left, right, (x - left[0]) / (right[0] - left[0]));
            let near = (1.0 - smoothstep(0.014, 0.022, x.abs()))
                * (1.0 - smoothstep(0.003, 0.007, (y - line[1]).abs()));
            position[2] -= 0.003 * near * smoothstep(0.001, 0.003, line[2] - z);
        }
        // The lips move less than the push where it already fades.
        for _ in 0..4 {
            let lips = self.landmarks(positions);
            let gaps = PAIRS.map(|[a, b]| lips[a][1] - lips[b][1] - REST);
            if gaps.iter().all(|gap| gap.abs() < 0.000_05) {
                break;
            }
            let open = [0.0, gaps[0], gaps[1], gaps[2], 0.0];
            for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
                let Some(next) = knots.iter().position(|knot| x < knot[0]).filter(|&k| k > 0)
                else {
                    continue;
                };
                let (left, right) = (knots[next - 1], knots[next]);
                let t = (x - left[0]) / (right[0] - left[0]);
                let open = open[next - 1] + (open[next] - open[next - 1]) * t;
                let deep = smoothstep(-0.05, -0.02, z - landmarks[62][2]);
                let height = y - (left[1] + (right[1] - left[1]) * t);
                let push = if height > 0.0 {
                    -0.35 * (1.0 - smoothstep(0.003, 0.014, height))
                } else {
                    0.65 * (1.0 - smoothstep(0.006, 0.026, -height))
                };
                position[1] += open * push * deep;
                if height <= 0.0 {
                    // The lower lip comes up in front of the inside of the upper one.
                    position[2] += 0.45 * open.max(0.0) * push * deep;
                }
            }
        }
    }
}

/// Region a local edit may move, on the average head: never the skull or the collar.
fn local_mask(feature: Feature, [x, y, z]: Vec3) -> f64 {
    let region = |offset: Vec3, size: Vec3| {
        let fade = |k: usize| 1.0 - smoothstep(0.68, 1.0, (offset[k] / size[k]).abs());
        fade(0) * fade(1) * fade(2)
    };
    match feature {
        Feature::Eyes => region(
            [x.abs() - 0.0311, y - 0.2995, z - 0.108],
            [0.025, 0.021, 0.04],
        ),
        Feature::Nose => region([x, y - 0.280, z - 0.132], [0.034, 0.040, 0.04]),
        Feature::Mouth => region([x, y - 0.231, z - 0.119], [0.041, 0.031, 0.046]),
        Feature::EarShape => region(
            [x.abs() - 0.084, y - 0.271, z - 0.018],
            [0.026, 0.044, 0.038],
        ),
        _ => 0.0,
    }
}

/// Approximately normal draw (sum of twelve uniforms).
fn normal(random: &mut Randomizer) -> f64 {
    (0..12).fold(0.0, |sum, _| sum + random.next_f64()) - 6.0
}

/// Solve a symmetric positive definite system by Cholesky decomposition.
fn solve(matrix: Vec<Vec<f64>>, mut x: Vec<f64>) -> Vec<f64> {
    let size = x.len();
    let mut lower = vec![vec![0.0; size]; size];
    for row in 0..size {
        for column in 0..=row {
            let known: f64 = (0..column).map(|k| lower[row][k] * lower[column][k]).sum();
            let rest = matrix[row][column] - known;
            lower[row][column] = if row == column {
                rest.sqrt()
            } else {
                rest / lower[column][column]
            };
        }
    }
    for row in 0..size {
        let known: f64 = (0..row).map(|k| lower[row][k] * x[k]).sum();
        x[row] = (x[row] - known) / lower[row][row];
    }
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size).map(|k| lower[k][row] * x[k]).sum();
        x[row] = (x[row] - known) / lower[row][row];
    }
    x
}

/// Area-weighted smooth vertex normals.
pub fn smooth_normals(positions: &[[f64; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    use crate::math::{add, cross, sub};
    let mut normals = vec![[0f32; 3]; positions.len()];
    for triangle in triangles {
        let [a, b, c] = triangle.map(|vertex| positions[vertex as usize]);
        let normal = cross(sub(b, a), sub(c, a));
        for &vertex in triangle {
            let sum = &mut normals[vertex as usize];
            *sum = narrow(add(wide(*sum), normal));
        }
    }
    normals
        .into_iter()
        .map(|normal| narrow(normalize(wide(normal))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Largest accepted distance to the JavaScript original, in millimeters.
    const TOLERANCE_MM: f64 = 0.001;

    #[test]
    fn heads_match_the_recorded_reference() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../reference/");
        let text = std::fs::read_to_string(format!("{root}faces.json")).unwrap();
        let faces: Value = serde_json::from_str(&text).unwrap();
        let model = Model::load();
        let mut worst = 0f64;
        for face in list(&faces) {
            let id = face["id"].as_str().unwrap();
            let profile: Profile = face["code"].as_str().unwrap().parse().unwrap();
            let identity = model.identity(&profile);
            let expected = list(&face["coefficients"]).iter().map(number);
            for (ours, theirs) in identity.coefficients.iter().zip(expected) {
                assert!((ours - theirs).abs() < 1e-9, "{id}: {ours} is not {theirs}");
            }
            let positions = model.positions(&profile, Expression::of(&profile));
            let recorded = std::fs::read(format!("{root}geometry/{id}.f32")).unwrap();
            let recorded = triples(&words(&recorded, f32::from_le_bytes));
            assert_eq!(recorded.len(), positions.len());
            for (ours, theirs) in positions.iter().zip(&recorded) {
                for axis in 0..3 {
                    worst = worst.max((ours[axis] - f64::from(theirs[axis])).abs() * 1000.0);
                }
            }
            let landmarks = model.landmarks(&positions);
            let expected: Vec<f64> = list(&face["landmarks"]).iter().map(number).collect();
            for (ours, theirs) in landmarks.as_flattened().iter().zip(expected) {
                assert!(
                    (ours - theirs).abs() < 1e-5,
                    "{id}: landmark {ours} is not {theirs}"
                );
            }
        }
        println!("50 heads, worst distance {worst} mm");
        assert!(worst < TOLERANCE_MM, "worst distance {worst} mm");
    }

    /// Eyes as open and mouths as level as those of people (Rana et al. 2023:
    /// 9.3 mm with a deviation of 1.1 between 20 and 39 years).
    #[test]
    fn faces_look_awake_and_calm() {
        const PEOPLE: u32 = 90;
        let model = Model::load();
        let kinds = [
            Presentation::Masculine,
            Presentation::Feminine,
            Presentation::Neutral,
        ];
        let middle = |points: &[Vec3], a: usize, b: usize| {
            [0, 1, 2].map(|k| (points[a][k] + points[b][k]) / 2.0)
        };
        let measure = |profile: &Profile, expression: Expression| {
            let points = model.landmarks(&model.positions(profile, expression));
            let gap = |a: [usize; 2], b: [usize; 2]| {
                let way = sub(middle(&points, a[0], a[1]), middle(&points, b[0], b[1]));
                way.iter().map(|v| v * v).sum::<f64>().sqrt() * 1000.0
            };
            let open = (gap([37, 38], [40, 41]) + gap([43, 44], [46, 47])) / 2.0;
            let corners = middle(&points, 48, 54)[1] - middle(&points, 62, 66)[1];
            [open, corners * 1000.0]
        };
        let faces: Vec<Profile> = (0..PEOPLE)
            .map(|k| Profile::new(k * 13 + 5, 18 + (k % 23) as u8, kinds[k as usize % 3]))
            .collect();
        let results: Vec<Vec<[f64; 2]>> = std::thread::scope(|scope| {
            let (faces, measure) = (&faces, &measure);
            let threads = Expression::ALL.map(|expression| {
                scope.spawn(move || faces.iter().map(|f| measure(f, expression)).collect())
            });
            threads.map(|one| one.join().expect("no panic")).into()
        });
        let mut means = Vec::new();
        for (expression, all) in Expression::ALL.into_iter().zip(&results) {
            let mean = [0, 1].map(|k| all.iter().map(|v| v[k]).sum::<f64>() / all.len() as f64);
            let spread = [0, 1].map(|k| {
                let square: f64 = all.iter().map(|v| (v[k] - mean[k]).powi(2)).sum();
                (square / all.len() as f64).sqrt()
            });
            println!(
                "{}: eyes {:.2} ± {:.2} mm, corners {:.2} ± {:.2} mm",
                expression.key(),
                mean[0],
                spread[0],
                mean[1],
                spread[1]
            );
            means.push(mean);
        }
        let usual = faces.iter().enumerate();
        let usual = usual.map(|(k, face)| results[Expression::of(face) as usize][k][0]);
        let closed = usual.filter(|&open| open < 6.1).count();
        println!("{closed} of {PEOPLE} have their eyes half closed");
        let [neutral, .., smile, _, sad, _] = means[..] else {
            panic!("eight expressions");
        };
        assert!((8.2..9.3).contains(&neutral[0]), "eyes {} mm", neutral[0]);
        assert!((-0.8..0.3).contains(&neutral[1]), "mouth {} mm", neutral[1]);
        assert!(smile[1] > 3.0, "smile {} mm", smile[1]);
        assert!(neutral[1] - sad[1] > 2.0, "sad {} mm", sad[1]);
        assert!(closed * 10 < PEOPLE as usize, "{closed} faces look sleepy");
    }
}
