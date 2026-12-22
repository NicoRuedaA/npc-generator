//! Compares portraits with pictures taken with the original program. Needs a
//! graphics card.

use std::path::Path;

use face_core::{Detail, FaceGenerator, Profile};
use face_render::{Renderer, View, headless};

const SIZE: u32 = 512;
/// Mean difference per channel, of 255. Graphics cards differ in where single
/// hairs land, so faces with a lot of hair differ the most.
const TOLERANCE: f64 = 2.0;

fn read_png(path: &Path) -> (Vec<u8>, usize) {
    let file = std::fs::File::open(path).unwrap();
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (SIZE, SIZE));
    (pixels, info.color_type.samples())
}

#[test]
fn portraits_match_the_original() {
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference");
    let faces = std::fs::read_to_string(reference.join("faces.json")).unwrap();
    let faces: Vec<serde_json::Value> = serde_json::from_str(&faces).unwrap();
    let (device, queue) = headless().unwrap();
    let generator = FaceGenerator::new();
    let mut renderer = Renderer::new(&device, &queue, generator.topology());
    let mut worst: (f64, &str) = (0.0, "");
    for face in &faces {
        let id = face["id"].as_str().unwrap();
        let profile: Profile = face["code"].as_str().unwrap().parse().unwrap();
        let model = renderer.load(&generator.generate(&profile, Detail::Full));
        let portrait = renderer.draw(&model, View::square(SIZE));
        let pixels = renderer.read(&portrait).wait(&device).unwrap();
        let (expected, channels) = read_png(&reference.join(format!("images/{id}.png")));
        let sum: u64 = pixels
            .chunks(4)
            .zip(expected.chunks(channels))
            .flat_map(|(a, b)| (0..3).map(|k| u64::from(a[k].abs_diff(b[k]))))
            .sum();
        let difference = sum as f64 / f64::from(SIZE * SIZE * 3);
        if difference > worst.0 {
            worst = (difference, id);
        }
    }
    println!(
        "worst mean difference: {:.3} of 255 (face {})",
        worst.0, worst.1
    );
    assert!(
        worst.0 < TOLERANCE,
        "face {} differs by {:.3}",
        worst.1,
        worst.0
    );
}
