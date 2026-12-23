//! Many portraits at once, without a window.

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use bevy_face::face_core::{Detail, FaceGenerator, Randomizer};
use bevy_face::face_render::{Camera, Framing, Renderer, View, headless};
use bevy_face::{Expression, Gaze, Lighting, Presentation, Profile};
use body_core::{BodyGenerator, Clothes, Look, Pose};

use crate::files::{file_name, parse_codes, save_png};

pub struct Options {
    pub output: PathBuf,
    /// Side of the pictures (pixels).
    pub size: u32,
    /// Random faces to make when there is no file with codes.
    pub count: usize,
    pub seed: u32,
    pub codes: Option<PathBuf>,
    pub lighting: Lighting,
    pub camera: Camera,
    /// The usual ones of each face without these.
    pub expression: Option<Expression>,
    pub gaze: Option<Gaze>,
    /// The whole player instead of head and shoulders.
    pub body: bool,
    pub clothes: Clothes,
    pub pose: Pose,
}

/// A random face with a random age and presentation.
pub fn random_profile(random: &mut Randomizer) -> Profile {
    let presentations = [
        Presentation::Masculine,
        Presentation::Feminine,
        Presentation::Neutral,
    ];
    let seed = random.next_u32();
    // Mostly young players, some veterans and coaches.
    let age = 17 + (random.next_f64().powf(1.7) * 42.0) as u8;
    Profile::new(seed, age, presentations[random.below(3) as usize])
}

fn profiles(options: &Options) -> Result<Vec<Profile>, Box<dyn Error>> {
    let Some(path) = &options.codes else {
        let mut random = Randomizer::new(options.seed);
        return Ok((0..options.count)
            .map(|_| random_profile(&mut random))
            .collect());
    };
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let (profiles, errors) = parse_codes(&text);
    match errors.is_empty() {
        true => Ok(profiles),
        false => Err(errors.join("\n").into()),
    }
}

/// Faces prepared at once. More only wait for the graphics card, and each takes
/// about a hundred megabytes with long hair.
const MOST_WORKERS: usize = 4;

/// Generate on a few cores, draw on this thread, save on two more.
pub fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let profiles = profiles(options)?;
    std::fs::create_dir_all(&options.output)?;
    let (device, queue) = headless()?;
    let generator = FaceGenerator::new();
    let bodies = options.body.then(|| BodyGenerator::new(&generator));
    let mut renderer = Renderer::new(&device, &queue, generator.topology());
    let view = View {
        camera: options.camera,
        lighting: options.lighting,
        framing: match options.body {
            true => Framing::Figure,
            false => Framing::Portrait,
        },
        width: options.size,
        height: options.size,
        draft: false,
    };
    let detail = if options.size <= 320 {
        Detail::Reduced
    } else {
        Detail::Full
    };
    let workers = std::thread::available_parallelism()?
        .get()
        .saturating_sub(2)
        // Large pictures need the memory themselves, and drawing them takes longer.
        .clamp(1, if options.size > 1000 { 2 } else { MOST_WORKERS });
    let start = Instant::now();

    let next = AtomicUsize::new(0);
    // Every worker already holds a finished face, of tens of megabytes when it
    // has long hair: none wait in between.
    let (face_sender, faces) = mpsc::sync_channel(0);
    let (picture_sender, pictures) = mpsc::sync_channel::<(usize, Vec<u8>)>(workers);
    let pictures = Mutex::new(pictures);
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        for _ in 0..workers {
            let sender = face_sender.clone();
            scope.spawn(|| {
                let sender = sender;
                while let Some(profile) = profiles.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Drawing stopped after an error.
                    let expression = options.expression.unwrap_or(Expression::of(profile));
                    let gaze = options.gaze.unwrap_or(Gaze::of(profile));
                    let player = match &bodies {
                        Some(bodies) => {
                            let look = Look {
                                expression,
                                gaze,
                                clothes: options.clothes,
                                pose: options.pose,
                                detail,
                            };
                            let figure = bodies.generate_with(&generator, profile, look);
                            (figure.face, Some((figure.body, figure.scale)))
                        }
                        None => {
                            let face = generator.generate_with(profile, expression, gaze, detail);
                            (face, None)
                        }
                    };
                    if sender.send(player).is_err() {
                        break;
                    }
                }
            });
        }
        drop(face_sender);
        for _ in 0..2 {
            scope.spawn(|| {
                loop {
                    let picture = pictures.lock().unwrap().recv();
                    let Ok((index, pixels)) = picture else { break };
                    let path = options.output.join(file_name(&profiles[index]));
                    if let Err(error) = save_png(&path, options.size, options.size, &pixels) {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("{}: {error}", path.display()));
                    }
                }
            });
        }
        let pictures = picture_sender;
        let positions: std::collections::HashMap<_, _> = profiles
            .iter()
            .enumerate()
            .map(|(index, profile)| (*profile, index))
            .collect();
        let faces = faces;
        for (done, (face, body)) in faces.iter().enumerate() {
            let model = match &body {
                Some((body, scale)) => renderer.load_figure(&face, body, *scale),
                None => renderer.load(&face),
            };
            let index = positions[&face.profile];
            drop((face, body));
            let portrait = renderer.draw(&model, view);
            let pixels = renderer.read(&portrait).wait(&device)?;
            pictures.send((index, pixels))?;
            if (done + 1) % 100 == 0 {
                println!("{} of {}", done + 1, profiles.len());
            }
        }
        Ok(())
    })?;
    let failures = failures.into_inner().unwrap();
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    let codes: String = profiles
        .iter()
        .map(|profile| format!("{profile}\n"))
        .collect();
    std::fs::write(options.output.join("codes.txt"), codes)?;
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "{} portraits in {seconds:.1} s: {}",
        profiles.len(),
        options.output.display()
    );
    Ok(())
}
