//! A face loaded into graphics memory.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use face_core::{
    CONTACT_SAMPLES, EyeRig, FIELD_COUNT, Face, HairPattern, HeadTopology, Mesh, NEIGHBORS,
    Parting, Pigment, Presentation, REDUCED_FRACTION, StrandMesh, bust_neighbors, srgb_to_linear,
};
use glam::DVec3;
use wgpu::util::DeviceExt;

use crate::uniforms::{Layout, Uniforms};

/// Vertex of every mesh except hair; unused values are zero.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub fields: [u8; FIELD_COUNT],
    /// Head: crease, curvature and eyelid masks. Lashes: strand shape.
    pub surface: [f32; 4],
    /// Position on the average head.
    pub template: [f32; 3],
    /// Lashes and tear line: head vertex they grow from.
    pub root: f32,
    pub facial_density: [f32; 2],
}

fn buffer(device: &wgpu::Device, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("face geometry"),
        contents: bytes,
        usage,
    })
}

fn vertex_buffer<T: Pod>(device: &wgpu::Device, vertices: &[T]) -> wgpu::Buffer {
    buffer(
        device,
        bytemuck::cast_slice(vertices),
        wgpu::BufferUsages::VERTEX,
    )
}

pub fn index_buffer(device: &wgpu::Device, indices: &[u32]) -> wgpu::Buffer {
    buffer(
        device,
        bytemuck::cast_slice(indices),
        wgpu::BufferUsages::INDEX,
    )
}

/// Mesh ready to draw.
pub struct Solid {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub vertex_count: u32,
    pub index_count: u32,
}

impl Solid {
    fn new(device: &wgpu::Device, mesh: &Mesh) -> Self {
        let vertices: Vec<MeshVertex> = (0..mesh.positions.len())
            .map(|vertex| MeshVertex {
                position: mesh.positions[vertex],
                normal: mesh.normals[vertex],
                uv: mesh.uvs[vertex],
                surface: mesh.surface.get(vertex).copied().unwrap_or_default(),
                root: mesh.roots.get(vertex).map_or(0.0, |&root| root as f32),
                ..Default::default()
            })
            .collect();
        Self {
            vertices: vertex_buffer(device, &vertices),
            indices: index_buffer(device, &mesh.indices),
            vertex_count: vertices.len() as u32,
            index_count: mesh.indices.len() as u32,
        }
    }
}

/// Hair, beard or eyebrows ready to draw.
pub struct Strands {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub full: u32,
    pub reduced: u32,
    pub occluders: u32,
    /// Shader values that never change: pigment, opacity, roots.
    pub look: Uniforms,
}

/// Level of detail of all strands in one image.
#[derive(Clone, Copy)]
pub struct StrandDetail {
    pub reduced: bool,
}

impl StrandDetail {
    /// Small pictures need fewer, wider strands.
    pub fn for_size(width: u32, height: u32) -> Self {
        Self {
            reduced: width.max(height) <= 320,
        }
    }

    pub fn width_scale(self) -> f64 {
        if self.reduced { 1.35 } else { 1.0 }
    }

    pub fn index_count(self, strands: &Strands) -> u32 {
        if self.reduced {
            strands.reduced
        } else {
            strands.full
        }
    }
}

/// Width that makes the occluding strands stand in for all of them.
pub const OCCLUDER_WIDTH: f64 = 3.0 / REDUCED_FRACTION;

/// First ambient occlusion value of each mesh.
#[derive(Clone, Copy, Default)]
pub struct OcclusionBlocks {
    pub envelope: u32,
    pub bust: u32,
    pub bun: u32,
    pub frames: u32,
    pub total: u32,
}

pub(crate) struct FaceData {
    pub head: wgpu::Buffer,
    /// Solid stand-in for the hair, for soft shadows.
    pub envelope: Option<wgpu::Buffer>,
    pub bust: Solid,
    pub bust_neighbors: wgpu::Buffer,
    pub bun: Option<Solid>,
    pub frames: Option<Solid>,
    pub lenses: Option<Solid>,
    pub lashes: Solid,
    pub tear_line: Solid,
    pub hair: Option<Strands>,
    pub beard: Option<Strands>,
    pub brows: Option<Strands>,
    pub blocks: OcclusionBlocks,
    /// Shader values of the skin, eyes and clothes.
    pub look: Uniforms,
    pub paper: [f64; 3],
    pub collar: [f64; 2],
    pub eye_apexes: [DVec3; 2],
    pub seed: u32,
    /// Not a classic face.
    pub varied: bool,
}

fn linear(color: [f64; 3]) -> [f64; 3] {
    color.map(srgb_to_linear)
}

fn luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Skin as it reflects light. The catalog tones come from pictures, where the
/// light has already made them more orange and brighter; `lightness` is 0..1.
fn living_skin(tone: [f64; 3], lightness: f64) -> [f64; 3] {
    let level = luminance(tone);
    let chroma = 0.70 + 0.16 * lightness.powi(2) + 0.18 * (1.0 - lightness).powi(4);
    let muted = tone.map(|value| level * (value / level).powf(chroma));
    let scale = (1.0 - 0.2 * lightness * lightness) * level / luminance(muted);
    muted.map(|value| value * scale)
}

/// Hair (sRGB) as it scatters light: hundreds of strands on top of each other
/// turn the catalog browns olive, unlike black, fair and grey hair.
fn living_hair(color: [f64; 3]) -> [f64; 3] {
    let level = luminance(color);
    let [low, high] = [f64::min, f64::max].map(|pick| color.into_iter().reduce(pick).unwrap());
    let step = |from: f64, to: f64, value: f64| ((value - from) / (to - from)).clamp(0.0, 1.0);
    let brown = step(0.08, 0.2, level)
        * (1.0 - step(0.55, 0.8, level))
        * step(0.1, 0.3, (high - low) / high.max(1e-6));
    let shift = [0.03, -0.035, 0.0];
    [0, 1, 2].map(|k| color[k] * (1.0 + shift[k] * brown))
}

/// Studio paper in a muted shade of the jersey color.
fn paper(kit: [f64; 3]) -> [f64; 3] {
    let kit = linear(kit);
    let level = luminance(kit);
    let target = level.clamp(0.015, 0.06);
    let tinted = kit.map(|value| level + (value - level) * 0.25);
    let tinted_level = luminance(tinted);
    if tinted_level < 1e-5 {
        return [target; 3];
    }
    tinted.map(|value| (value * target / tinted_level).max(0.0))
}

struct StrandStyle {
    tip_lightening: f64,
    opacity: [f64; 2],
    min_pixels: f64,
    block: u32,
    /// Close the edges of dense hair; classic faces keep their haze.
    dither: f64,
    /// 1 for the softer light of new faces.
    real: f64,
}

/// Static inputs shared by every face.
pub struct Loader<'a> {
    pub device: &'a wgpu::Device,
    pub topology: &'a HeadTopology,
    pub mesh_layout: &'a Arc<Layout>,
    pub hair_layout: &'a Arc<Layout>,
}

impl Loader<'_> {
    pub fn load(&self, face: &Face) -> FaceData {
        let device = self.device;
        let appearance = &face.appearance;
        let count = self.topology.vertex_count as u32;
        let solid = |mesh: &Mesh| Solid::new(device, mesh);
        let bust = solid(&face.bust.mesh);
        let bun = face.bun.as_ref().map(solid);
        let frames = face.glasses.as_ref().map(|glasses| solid(&glasses.frames));
        let mut blocks = OcclusionBlocks {
            envelope: count,
            ..Default::default()
        };
        blocks.bust = count
            * if appearance.hair_style.is_some() {
                2
            } else {
                1
            };
        blocks.bun = blocks.bust + bust.vertex_count;
        blocks.frames = blocks.bun + bun.as_ref().map_or(0, |mesh| mesh.vertex_count);
        blocks.total = blocks.frames + frames.as_ref().map_or(0, |mesh| mesh.vertex_count);

        let strands = |mesh: &StrandMesh, pigment: &Pigment, style: StrandStyle| {
            (mesh.strand_count > 0).then(|| self.strands(mesh, pigment, style))
        };
        let rigs = &face.eyes.rigs;
        let varied = face.profile.variation().is_some();
        FaceData {
            head: vertex_buffer(device, &self.head(face)),
            envelope: appearance
                .hair_style
                .map(|_| vertex_buffer(device, &envelope(face))),
            bust_neighbors: neighbor_buffer(
                device,
                &bust_neighbors(face.bust.mesh.positions.len()),
            ),
            lenses: face.glasses.as_ref().map(|glasses| solid(&glasses.lenses)),
            lashes: solid(&face.eyes.lashes),
            tear_line: solid(&face.eyes.tear_line),
            hair: strands(
                &face.hair,
                &appearance.hair,
                StrandStyle {
                    tip_lightening: 0.45,
                    opacity: if varied { [0.86, 0.35] } else { [0.9, 0.35] },
                    min_pixels: 0.6,
                    block: blocks.envelope,
                    dither: if varied { 0.5 } else { 0.0 },
                    real: if varied { 1.0 } else { 0.0 },
                },
            ),
            beard: strands(
                &face.beard,
                &appearance.beard,
                StrandStyle {
                    tip_lightening: 0.25,
                    opacity: [0.66, 0.3],
                    min_pixels: 0.5,
                    block: 0,
                    dither: if varied { 1.0 } else { 0.0 },
                    real: 0.0,
                },
            ),
            brows: strands(
                &face.brows,
                &appearance.brow,
                StrandStyle {
                    tip_lightening: 0.12,
                    opacity: if varied { [0.62, 0.25] } else { [0.7, 0.3] },
                    min_pixels: 0.55,
                    block: 0,
                    dither: if varied { 0.4 } else { 0.0 },
                    real: 0.0,
                },
            ),
            look: self.look(face),
            paper: paper(appearance.kit_primary),
            collar: [face.bust.collar_height, face.bust.collar_z],
            eye_apexes: [0, 1].map(|side| DVec3::from(rigs[side].apex)),
            seed: face.profile.seed(),
            varied,
            bust,
            bun,
            frames,
            blocks,
        }
    }

    fn head(&self, face: &Face) -> Vec<MeshVertex> {
        let topology = self.topology;
        (0..topology.vertex_count)
            .map(|vertex| {
                let ([crease, curvature], [lash, wet]) =
                    (face.surface[vertex], topology.eye_masks[vertex]);
                MeshVertex {
                    position: face.positions[vertex],
                    normal: face.normals[vertex],
                    uv: topology.uvs[vertex],
                    fields: topology.fields[vertex],
                    surface: [crease, curvature, lash, wet],
                    template: topology.template[vertex],
                    root: 0.0,
                    facial_density: face.facial_density[vertex],
                }
            })
            .collect()
    }

    fn strands(&self, mesh: &StrandMesh, pigment: &Pigment, style: StrandStyle) -> Strands {
        let base = linear(if style.real > 0.5 {
            living_hair(pigment.base)
        } else {
            pigment.base
        });
        // The sun bleaches the tips of light hair.
        let light = ((luminance(base) - 0.02) / 0.23).clamp(0.0, 1.0);
        let tips = style.tip_lightening * light * light * (3.0 - 2.0 * light);
        let mut look = Uniforms::new(self.hair_layout);
        look.set("uHairPigment", &base)
            .set("uHairGrey", &linear(pigment.grey))
            .set(
                "uHairFibre",
                &[tips, pigment.grey_fraction, mesh.roughness, mesh.tip_fade],
            )
            .set("uHairCenter", &face_core::HEAD_CENTER)
            .set("uStrandReal", &[style.real])
            .set("uStrandDither", &[style.dither])
            .set("uStrandOpacity", &style.opacity)
            .set("uStrandMinPixels", &[style.min_pixels])
            .set_int("uAoBase", &[style.block as i32]);
        Strands {
            vertices: vertex_buffer(self.device, &mesh.vertices),
            indices: index_buffer(self.device, &mesh.indices),
            full: mesh.indices.len() as u32,
            reduced: mesh.reduced_indices as u32,
            occluders: mesh.occluder_indices as u32,
            look,
        }
    }

    fn look(&self, face: &Face) -> Uniforms {
        let topology = self.topology;
        let appearance = &face.appearance;
        let flag = |value: bool| if value { 1.0 } else { 0.0 };
        let mut look = Uniforms::new(self.mesh_layout);

        // Field ranges come in groups of four, padded to whole vectors.
        look.set("uFieldMin", &topology.field_ranges.map(|(low, _)| low))
            .set("uFieldMax", &topology.field_ranges.map(|(_, high)| high))
            .set("uRegionAnchors", topology.region_anchors.as_flattened());

        let regions = &face.skin_regions;
        let detail = &regions.detail;
        let darker = |color: [f64; 3]| linear(color).map(|value| value * 0.62);
        let (mut skin, mut lip) = (linear(appearance.skin), linear(appearance.lip));
        if detail.is_some() {
            skin = living_skin(skin, regions.lightness);
            lip = living_skin(lip, regions.lightness);
        }
        look.set("uSkin", &skin)
            .set("uLip", &lip)
            .set("uIris", &linear(appearance.iris))
            .set("uHair", &linear(appearance.hair.mean()))
            .set("uBeardRoot", &darker(appearance.beard.mean()))
            .set("uBrowRoot", &darker(appearance.brow.mean()))
            .set("uKitPrimary", &linear(appearance.kit_primary))
            .set("uKitSecondary", &linear(appearance.kit_secondary))
            .set(
                "uSkinRegions",
                &[
                    regions.redness,
                    regions.periorbital,
                    regions.beard_shadow,
                    regions.oiliness,
                ],
            )
            .set("uSkinLightness", &[regions.lightness])
            .set("uSkinMottleOffset", &regions.mottle_offset)
            .set(
                "uSkinDetail",
                &detail.map_or([0.0; 4], |d| [d.pores, d.blemishes, d.moles, d.veins]),
            )
            .set(
                "uSkinDetail2",
                &detail.map_or([0.0; 4], |d| {
                    let closed = !face.expression.opens_mouth();
                    [d.age_spots, d.dark_circles, 1.0, flag(closed)]
                }),
            )
            .set(
                "uLidCrease",
                &detail.map_or([0.0; 4], |d| {
                    [d.lid.height * 0.001, d.lid.depth, d.lid.inner, d.lid.hood]
                }),
            )
            .set(
                "uFrame",
                &face.glasses.as_ref().map_or([0.0; 4], |glasses| {
                    let [r, g, b] = glasses.color;
                    [r, g, b, glasses.metal]
                }),
            )
            .set(
                "uSkinAge",
                &detail.map_or([0.0; 4], |_| {
                    let seed = face.profile.seed() / 2;
                    let female = match face.profile.presentation() {
                        Presentation::Masculine => 0.0,
                        Presentation::Feminine => 1.0,
                        Presentation::Neutral => f64::from(seed % 2),
                    };
                    let light = 6.0 + 6.0 * f64::from(seed / 2 % 2) + 3.0 * female;
                    // The pictures are of about 22, 45 and 70 years.
                    let age = (f64::from(face.profile.age()) - 22.0) / 24.0;
                    [light, 3.0 * female, age.clamp(0.0, 2.0), 0.65]
                }),
            )
            .set(
                "uSkinScan",
                &detail.map_or([1.0, 0.0, 0.0, 0.0], |d| {
                    let side = if face.profile.seed().is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    let young = 1.0 - (f64::from(face.profile.age()) - 16.0) / 30.0;
                    let relief = 0.7 + 0.8 * d.pores - 0.25 * young.clamp(0.0, 1.0);
                    [side, relief * 0.001, 0.75, 1.0]
                }),
            )
            .set(
                "uFlags",
                &[
                    flag(appearance.freckles),
                    flag(appearance.scar),
                    appearance.age_shading,
                    0.0,
                ],
            )
            .set(
                "uFacialUnderlay",
                &[
                    face.underlay.beard_tint,
                    face.underlay.beard_follicles,
                    face.underlay.brow_tint,
                    0.0,
                ],
            )
            .set(
                "uCollarPlane",
                &[face.bust.collar_height, face.bust.collar_z],
            );

        let (mut region, mut volume, mut softness, mut tint) = ([0.0; 4], [0.0; 4], 1.0, 0.0);
        let mut shape = [0.0; 2];
        if let Some(style) = &appearance.hair_style {
            let pattern = match style.pattern {
                HairPattern::Plain | HairPattern::CenterPart => 0.0,
                HairPattern::Curly => 1.0,
                HairPattern::Braids => 2.0,
                HairPattern::Bun => 3.0,
                HairPattern::SidePart => 4.0,
            };
            region = [style.hairline, style.back, style.fade, style.thickness];
            volume = [style.top, style.texture, pattern, 1.0];
            shape = style.hairline_personality();
            softness = style.hairline_softness();
            tint = style.scalp_tint();
        }
        let part = face.part.map_or([0.0; 3], |part| {
            let kind = match part.kind {
                Parting::None => 0.0,
                Parting::Side => 1.0,
                Parting::Center | Parting::Natural => 2.0,
            };
            [kind, part.x0, part.slope]
        });
        look.set("uHairStyle", &region)
            .set("uHairStyle2", &volume)
            .set("uHairlineShape", &shape)
            .set("uHairlineSoftness", &[softness])
            .set("uHairPart", &[part[0], part[1], part[2], tint]);

        let average = |points: &[usize]| {
            [0, 1, 2].map(|axis| {
                let sum: f64 = points.iter().map(|&k| face.landmarks[k][axis]).sum();
                sum / points.len() as f64
            })
        };
        let anchors: [&[usize]; 9] = [
            &[19, 24],
            &[36],
            &[45],
            &[40, 41],
            &[46, 47],
            &[31],
            &[35],
            &[48],
            &[54],
        ];
        look.set("uAgeAnchors", anchors.map(average).as_flattened());

        let eyes = &face.eyes;
        let rigs = |read: &dyn Fn(&EyeRig) -> Vec<f64>| -> Vec<f64> {
            eyes.rigs.iter().flat_map(read).collect()
        };
        let with = |point: [f64; 3], w: f64| [point.as_slice(), &[w]].concat();
        let iris = &eyes.iris;
        look.set(
            "uEyeCenters",
            &rigs(&|eye| with(eye.ball.center, eye.ball.radius)),
        )
        .set("uEyeAxes", &rigs(&|eye| with(eye.axis, 0.0)))
        .set("uEyeUps", &rigs(&|eye| eye.up.to_vec()))
        .set("uIrisCenters", &rigs(&|eye| eye.iris_center.to_vec()))
        .set(
            "uIrisNormals",
            &rigs(&|eye| with(eye.iris_normal, eye.iris_radius)),
        )
        .set(
            "uCorneas",
            &rigs(&|eye| with(eye.cornea.center, eye.cornea.radius)),
        )
        .set("uInnerCanthi", &rigs(&|eye| eye.inner_corner.to_vec()))
        .set(
            "uLidContact",
            &rigs(&|eye| {
                const { assert!(CONTACT_SAMPLES == 32) };
                eye.lid_contact.iter().map(|&angle| angle.into()).collect()
            }),
        )
        .set(
            "uIrisDetail",
            &[
                iris.pupil,
                iris.collarette,
                iris.fiber_contrast,
                iris.crypts,
            ],
        )
        .set(
            "uIrisDetail2",
            &[iris.limbal_ring, iris.central_tint, iris.vessels, 0.0],
        )
        .set("uIrisOffset", &iris.offset)
        .set("uLashRoot", &linear(eyes.lash_root))
        .set("uLashTip", &linear(eyes.lash_tip));
        look
    }
}

fn envelope(face: &Face) -> Vec<MeshVertex> {
    face.envelope_positions
        .iter()
        .zip(&face.envelope_normals)
        .map(|(&position, &normal)| MeshVertex {
            position,
            normal,
            ..Default::default()
        })
        .collect()
}

pub fn neighbor_buffer(device: &wgpu::Device, neighbors: &[[i32; NEIGHBORS]]) -> wgpu::Buffer {
    vertex_buffer(device, neighbors)
}
