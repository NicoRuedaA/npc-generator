//! Fine skin detail taken from a scanned head.
//!
//! Derived from "Infinite, 3D Head Scan" by Lee Perry-Smith (CC BY 3.0); see
//! `data/LICENSE-SCAN.txt` and `tools/build_skin_scan.py`.

use wgpu::{TextureFormat, TextureUsages, TextureView};

const RELIEF: &[u8] = include_bytes!("../data/skin-relief.png");
const TONE: &[u8] = include_bytes!("../data/skin-tone.png");
/// From MakeHuman (CC0); see `tools/build_skin_ages.py`.
const AGES: &[u8] = include_bytes!("../data/skin-ages.png");
/// From generated pictures; see `data/LICENSE-MICRO.txt`.
const MICRO: &[u8] = include_bytes!("../data/skin-micro.png");
/// From photographs (CC BY); see `data/LICENSE-IRISES.txt`.
const IRISES: &[u8] = include_bytes!("../data/irises.png");

/// Height (one channel) and tone (brightness, redness, shine) of the skin.
pub struct SkinScan {
    pub relief: TextureView,
    pub tone: TextureView,
    /// Relative color of the face by tone, sex and age.
    pub ages: TextureView,
    /// Pores of forehead, cheek and nose, and lines of the lips.
    pub micro: TextureView,
    /// Patterns of four irises.
    pub irises: TextureView,
}

struct Pixels {
    side: usize,
    channels: usize,
    data: Vec<u8>,
}

impl Pixels {
    /// The images are fixed at build time, so malformed data is a packaging bug.
    fn decode(bytes: &[u8]) -> Self {
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("skin image");
        let mut data = vec![0; reader.output_buffer_size().expect("skin image size")];
        let info = reader.next_frame(&mut data).expect("skin image data");
        Self {
            side: info.width as usize,
            channels: info.color_type.samples(),
            data,
        }
    }

    /// Graphics cards have no three-channel images.
    fn opaque(self) -> Self {
        let data = self.data.as_chunks::<3>().0;
        Self {
            channels: 4,
            data: data.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
            ..self
        }
    }

    /// Half the size, for skin seen from further away.
    fn halved(&self) -> Self {
        let side = self.side / 2;
        let at = |x: usize, y: usize, channel: usize| {
            u32::from(self.data[(y * self.side + x) * self.channels + channel])
        };
        let mut data = Vec::with_capacity(side * side * self.channels);
        for y in 0..side {
            for x in 0..side {
                for channel in 0..self.channels {
                    let sum = at(2 * x, 2 * y, channel)
                        + at(2 * x + 1, 2 * y, channel)
                        + at(2 * x, 2 * y + 1, channel)
                        + at(2 * x + 1, 2 * y + 1, channel);
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        Self {
            side,
            data,
            ..*self
        }
    }

    fn upload(
        self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: TextureFormat,
    ) -> TextureView {
        let levels = self.side.ilog2() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("face skin scan"),
            size: wgpu::Extent3d {
                width: self.side as u32,
                height: self.side as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut pixels = self;
        for level in 0..levels {
            let side = pixels.side as u32;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level: level,
                    ..texture.as_image_copy()
                },
                &pixels.data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * pixels.channels as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
            if side > 1 {
                pixels = pixels.halved();
            }
        }
        texture.create_view(&Default::default())
    }
}

impl SkinScan {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            relief: Pixels::decode(RELIEF).upload(device, queue, TextureFormat::R8Unorm),
            tone: Pixels::decode(TONE)
                .opaque()
                .upload(device, queue, TextureFormat::Rgba8Unorm),
            ages: Pixels::decode(AGES)
                .opaque()
                .upload(device, queue, TextureFormat::Rgba8Unorm),
            micro: Pixels::decode(MICRO).upload(device, queue, TextureFormat::Rgba8Unorm),
            irises: Pixels::decode(IRISES).opaque().upload(
                device,
                queue,
                TextureFormat::Rgba8Unorm,
            ),
        }
    }
}
