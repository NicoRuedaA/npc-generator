//! Shader programs, assembled from the GLSL sources.

use std::sync::Arc;

use wgpu::naga::ShaderStage;

use crate::uniforms::Layout;

macro_rules! source {
    ($name:literal) => {
        include_str!(concat!("../shaders/", $name))
    };
}

const CLIP: &str = source!("clip.glsl");
const HASH: &str = source!("hash.glsl");
const STUDIO: &str = source!("studio.glsl");
const LENS: &str = source!("lens.glsl");

/// A vertex and a fragment shader that share one uniform block.
pub struct Program {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
    pub layout: Arc<Layout>,
}

impl Program {
    fn new(
        device: &wgpu::Device,
        name: &str,
        [bindings, uniforms]: [&str; 2],
        vertex: &str,
        fragment: &[&str],
    ) -> Self {
        let module = |stage, parts: &[&str]| {
            let source = ["#version 450\n", bindings, uniforms, &parts.concat()].concat();
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Glsl {
                    shader: source.into(),
                    stage,
                    defines: &[],
                },
            })
        };
        Self {
            vertex: module(ShaderStage::Vertex, &[CLIP, vertex]),
            fragment: module(ShaderStage::Fragment, fragment),
            layout: Arc::new(Layout::parse(uniforms)),
        }
    }
}

pub struct Programs {
    pub mesh: Program,
    /// The same for players with a body. Apart, so that portraits keep a
    /// shader that never changes with it, nor do their pixels.
    pub figure: Program,
    pub hair: Program,
    pub background: Program,
    pub depth: Program,
    pub occlusion: Program,
    pub smooth: Program,
    pub blur: Program,
    pub scatter: Program,
    pub composite: Program,
}

impl Programs {
    pub fn new(device: &wgpu::Device) -> Self {
        let scene = source!("scene.bindings.glsl");
        let post = source!("post.bindings.glsl");
        let screen = source!("fullscreen.vert");
        let program = |name, inputs, vertex, fragment: &[&str]| {
            Program::new(device, name, inputs, vertex, fragment)
        };
        Self {
            mesh: program(
                "face mesh",
                [scene, source!("mesh.uniforms.glsl")],
                source!("mesh.vert"),
                &[STUDIO, source!("mesh.frag")],
            ),
            figure: program(
                "face figure",
                [scene, source!("mesh.uniforms.glsl")],
                source!("mesh.vert"),
                &["#define WHOLE_BODY\n", STUDIO, source!("mesh.frag")],
            ),
            hair: program(
                "face hair",
                [scene, source!("hair.uniforms.glsl")],
                source!("hair.vert"),
                &[STUDIO, source!("hair.frag")],
            ),
            background: program(
                "face background",
                [scene, source!("background.uniforms.glsl")],
                screen,
                &[source!("background.frag")],
            ),
            depth: program(
                "face shadows",
                ["", source!("depth.uniforms.glsl")],
                source!("depth.vert"),
                &[HASH, source!("depth.frag")],
            ),
            occlusion: program(
                "face occlusion",
                [
                    source!("occlusion.bindings.glsl"),
                    source!("occlusion.uniforms.glsl"),
                ],
                source!("occlusion.vert"),
                &[source!("occlusion.frag")],
            ),
            smooth: program(
                "face occlusion smoothing",
                [
                    source!("smooth.bindings.glsl"),
                    source!("smooth.uniforms.glsl"),
                ],
                source!("smooth.vert"),
                &[source!("smooth.frag")],
            ),
            blur: program(
                "face blur",
                [post, source!("blur.uniforms.glsl")],
                screen,
                &[LENS, source!("blur.frag")],
            ),
            scatter: program(
                "face scattering",
                [post, source!("scatter.uniforms.glsl")],
                screen,
                &[source!("scatter.frag")],
            ),
            composite: program(
                "face composite",
                [post, source!("composite.uniforms.glsl")],
                screen,
                &[HASH, LENS, source!("composite.frag")],
            ),
        }
    }
}

/// Adds a take of the picture, and of the light on its skin, to the others.
pub fn add(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("face takes"),
        source: wgpu::ShaderSource::Wgsl(source!("add.wgsl").into()),
    })
}

/// Copies one sample of the multisampled depth: averaged depths would belong
/// to no surface.
pub fn depth_copy(device: &wgpu::Device) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("face depth copy"),
        source: wgpu::ShaderSource::Wgsl(source!("depth_copy.wgsl").into()),
    })
}
