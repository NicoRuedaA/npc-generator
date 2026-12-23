//! Ambient occlusion: how much of the surroundings each vertex sees.
//!
//! The face is drawn from many fixed directions into depth maps; every vertex
//! then checks from how many of them it is visible. The camera plays no part,
//! so this runs once per face.

use crate::casters::{Casters, Stage, StrandCaster};
use crate::lighting::{VOLUME_CENTER, VOLUME_RADIUS, directions};
use crate::model::{FaceData, OCCLUDER_WIDTH, Solid};
use crate::pipelines::{DEPTH_FORMAT, OCCLUSION_FORMAT};
use crate::portrait::Renderer;
use crate::uniforms::{Arena, Uniforms};

const DIRECTIONS: usize = 32;
/// Side of each depth map.
const SIZE: u32 = 192;
/// Vertices per row of the result.
const WIDTH: u32 = 256;

impl Renderer {
    /// Depth maps of all directions, reused by every face.
    pub(crate) fn occlusion_depths(device: &wgpu::Device) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("face occlusion depths"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: DIRECTIONS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    /// Visibility of every vertex, `WIDTH` per row.
    pub(crate) fn bake_occlusion(&self, face: &FaceData) -> wgpu::TextureView {
        let device = &self.device;
        let height = face.blocks.total.div_ceil(WIDTH);
        let target = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("face occlusion"),
                size: wgpu::Extent3d {
                    width: WIDTH,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: OCCLUSION_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (raw, smooth) = (target(), target());
        let [raw_view, smooth_view] = [&raw, &smooth].map(|t| t.create_view(&Default::default()));

        // Everything that is drawn goes into one uniform buffer first.
        let mut arena = Arena::default();
        let stage = Stage {
            layout: &self.programs.depth.layout,
            indices: &self.head_indices,
            parts: &self.topology.parts,
        };
        let strands = [&face.hair, &face.beard]
            .into_iter()
            .flatten()
            .map(|strands| StrandCaster {
                strands,
                index_count: strands.occluders,
                width_scale: OCCLUDER_WIDTH,
                coverage: 1.0,
            });
        let casters = Casters {
            strands: strands.collect(),
            lashes: false,
            eyes: true,
            envelope: true,
            skip_socket: false,
        };
        let pipelines = &self.pipelines.occlusion_shadows;
        let maps: Vec<_> = directions(DIRECTIONS)
            .map(|direction| stage.casters(&mut arena, pipelines, face, direction, SIZE, &casters))
            .collect();

        let texture_size = [WIDTH as i32, height as i32];
        let texel = 1.0 / f64::from(SIZE);
        let axes: Vec<f64> = directions(DIRECTIONS).flat_map(|d| d.to_array()).collect();
        let mut gather = Uniforms::new(&self.programs.occlusion.layout);
        gather
            .set("uAoDirections", &axes)
            .set("uVolume", &VOLUME_CENTER.extend(VOLUME_RADIUS).to_array())
            .set(
                "uBias",
                &[2.0 * VOLUME_RADIUS * texel * 1.25, 1.5 * texel, texel],
            )
            .set_int("uTarget", &texture_size);
        let mut average = Uniforms::new(&self.programs.smooth.layout);
        average.set_int("uTarget", &texture_size);
        let blocks = &face.blocks;
        let head_count = self.topology.vertex_count as u32;
        let mut points: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        let mut smoothed: Vec<(&wgpu::Buffer, u32, u32)> = Vec::new();
        let mut block = |vertices, neighbors: Option<_>, count, base: u32| {
            points.push((
                vertices,
                count,
                arena.push(gather.set_int("uBase", &[base as i32])),
            ));
            if let Some(neighbors) = neighbors {
                let uniforms = arena.push(average.set_int("uBase", &[base as i32]));
                smoothed.push((neighbors, count, uniforms));
            }
        };
        block(&face.head, Some(&self.head_neighbors), head_count, 0);
        if let Some(envelope) = &face.envelope {
            block(
                envelope,
                Some(&self.head_neighbors),
                head_count,
                blocks.envelope,
            );
        }
        let bust = &face.bust;
        block(
            &bust.vertices,
            Some(&face.bust_neighbors),
            bust.vertex_count,
            blocks.bust,
        );
        for (mesh, base) in [
            (&face.bun, blocks.bun),
            (&face.frames, blocks.frames),
            (&face.hat, blocks.hat),
        ] {
            if let Some(Solid {
                vertices,
                vertex_count,
                ..
            }) = mesh
            {
                block(vertices, None, *vertex_count, base);
            }
        }

        let buffer = arena.upload(device);
        let layouts = &self.pipelines.layouts;
        let shadow_bindings = self.bind(&layouts.shadow, &self.programs.depth, &buffer, &[]);
        let gather_bindings = self.bind(
            &layouts.occlusion,
            &self.programs.occlusion,
            &buffer,
            &[
                wgpu::BindingResource::Sampler(&self.samplers.compare),
                wgpu::BindingResource::TextureView(
                    &self.occlusion_depths.create_view(&Default::default()),
                ),
            ],
        );
        let smooth_bindings = self.bind(
            &layouts.smooth,
            &self.programs.smooth,
            &buffer,
            &[
                wgpu::BindingResource::Sampler(&self.samplers.nearest),
                wgpu::BindingResource::TextureView(&raw_view),
            ],
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        for (layer, draws) in maps.iter().enumerate() {
            let view = self
                .occlusion_depths
                .create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
            let mut pass = shadow_pass(&mut encoder, &view);
            for draw in draws {
                draw.record(&mut pass, &shadow_bindings);
            }
        }
        let passes = [
            (
                &raw_view,
                wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                &points,
                &self.pipelines.occlusion,
                &gather_bindings,
            ),
            // Meshes without neighbors keep their raw values.
            (
                &smooth_view,
                wgpu::LoadOp::Load,
                &smoothed,
                &self.pipelines.smooth,
                &smooth_bindings,
            ),
        ];
        for (index, (view, load, blocks, pipeline, bindings)) in passes.into_iter().enumerate() {
            if index == 1 {
                encoder.copy_texture_to_texture(
                    raw.as_image_copy(),
                    smooth.as_image_copy(),
                    raw.size(),
                );
            }
            let mut pass = color_pass(&mut encoder, view, load);
            pass.set_pipeline(pipeline);
            for (vertices, count, uniforms) in blocks {
                pass.set_bind_group(0, bindings, &[*uniforms]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.draw(0..*count, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        smooth_view
    }
}

/// Pass that draws only into an empty depth map.
pub fn shadow_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("face shadows"),
        depth_stencil_attachment: Some(depth_attachment(view, wgpu::StoreOp::Store)),
        ..Default::default()
    })
}

pub fn depth_attachment(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.0),
            store,
        }),
        stencil_ops: None,
    }
}

/// Pass that draws only colors.
pub fn color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("face image"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}
