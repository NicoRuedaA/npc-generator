//! Many portraits at once, without a window.

use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use bevy_face::face_core::{Detail, FaceGenerator, Randomizer};
use bevy_face::face_render::{Camera, Framing, Renderer, View, headless};
use bevy_face::{Expression, Gaze, Lighting, Presentation, Profile};
use bevy_face::{Feature, Kit, Team};
use body_core::{BodyGenerator, Clothes, Garment, Look, Pose};

use closet::Closet;

use crate::files::{file_name, parse_codes, save_png};

/// Who to make.
#[derive(Clone, Debug)]
pub struct People {
    /// Random faces to make when there is no file with codes.
    pub count: usize,
    pub seed: u32,
    /// A squad of so many players instead of `count` faces.
    pub team: Option<usize>,
    pub wanted: Wanted,
    pub codes: Option<PathBuf>,
}

pub struct Options {
    pub output: PathBuf,
    /// Side of the pictures (pixels).
    pub size: u32,
    pub people: People,
    pub lighting: Lighting,
    pub camera: Camera,
    /// The usual ones of each face without these.
    pub expression: Option<Expression>,
    pub gaze: Option<Gaze>,
    /// The whole player instead of head and shoulders.
    pub body: bool,
    /// The usual ones of each person without this.
    pub clothes: Option<Clothes>,
    pub pose: Pose,
    /// Names of garments that everybody has on, whom they are made for.
    pub wear: Vec<String>,
}

/// What random players have to be like.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// People of a Spanish town instead of players.
    pub town: bool,
    /// All of them in the uniform of this trade, a value of `Extra::Trade`.
    pub trade: Option<u8>,
    pub presentation: Option<Presentation>,
    /// Youngest and oldest.
    pub ages: Option<(u8, u8)>,
    /// First and last skin tone, from 1 to 8.
    pub skin: Option<(u32, u32)>,
    /// Beginning of the name of the haircut, or `shaved`.
    pub hair: Option<String>,
    pub kit: Option<Kit>,
}

impl Wanted {
    fn suits(&self, profile: &Profile) -> bool {
        let tone = profile.get(Feature::Skin) + 1;
        let skin = self.skin.is_none_or(|(a, b)| (a..=b).contains(&tone));
        let hair = self.hair.as_ref().is_none_or(|wanted| {
            let name = profile.haircut_name().unwrap_or("hair/shaved");
            name["hair/".len()..].starts_with(wanted.as_str())
        });
        skin && hair
    }

    /// A random player like that.
    fn player(&self, random: &mut Randomizer) -> Option<Profile> {
        /// The rarest haircut on one skin tone is one in some thousands.
        const TRIES: usize = 200_000;
        if self.town {
            return (0..TRIES).find_map(|_| self.citizen(random.next_u32()));
        }
        (0..TRIES).find_map(|_| {
            let mut profile = random_profile(random);
            if let Some(presentation) = self.presentation {
                profile = Profile::new(profile.seed(), profile.age(), presentation);
            }
            if let Some((youngest, oldest)) = self.ages {
                // Spread as the usual ages, from 17 to 58.
                let share = f64::from(profile.age() - 17) / 42.0;
                let age = youngest + (share * f64::from(oldest - youngest + 1)) as u8;
                profile = Profile::new(profile.seed(), age.min(oldest), profile.presentation());
            }
            if let Some(kit) = self.kit {
                profile = profile.with_kit(kit);
            }
            self.suits(&profile).then_some(profile)
        })
    }

    /// The person of a seed, if it is like that.
    fn citizen(&self, seed: u32) -> Option<Profile> {
        let mut person = Profile::someone(seed);
        let (youngest, oldest) = self.ages.unwrap_or((0, u8::MAX));
        let presentation = self.presentation.unwrap_or(person.presentation());
        if !(youngest..=oldest).contains(&person.age())
            || presentation != person.presentation()
            || self.trade.is_some() && person.is_minor()
        {
            return None;
        }
        if let Some(trade) = self.trade {
            person = person.working_as(trade);
        }
        if let Some(kit) = self.kit {
            person = person.with_kit(kit);
        }
        self.suits(&person).then_some(person)
    }

    fn team(&self, seed: u32, players: usize) -> Team {
        // Half of the squads are of men.
        let presentation = self.presentation.unwrap_or(match seed % 2 {
            0 => Presentation::Feminine,
            _ => Presentation::Masculine,
        });
        let team = Team::new(seed, presentation);
        Team {
            players,
            ages: self.ages.unwrap_or(team.ages),
            kit: self.kit,
            ..team
        }
    }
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

impl People {
    pub fn profiles(&self) -> Result<Vec<Profile>, Box<dyn Error>> {
        let Some(path) = &self.codes else {
            let wanted = &self.wanted;
            let profiles = match self.team {
                Some(players) => wanted
                    .team(self.seed, players)
                    .profiles_where(|profile| wanted.suits(profile))
                    .into_iter()
                    .map(|profile| wanted.suits(&profile).then_some(profile))
                    .collect(),
                None => {
                    let mut random = Randomizer::new(self.seed);
                    (0..self.count)
                        .map(|_| wanted.player(&mut random))
                        .collect()
                }
            };
            let profiles: Option<_> = profiles;
            return Ok(profiles.ok_or("nobody is like that: change the filters")?);
        };
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let (profiles, errors) = parse_codes(&text);
        match errors.is_empty() {
            true => Ok(profiles),
            false => Err(errors.join("\n").into()),
        }
    }
}

/// Faces prepared at once. More only wait for the graphics card, and each takes
/// about a hundred megabytes with long hair.
const MOST_WORKERS: usize = 4;

/// Generate on a few cores, draw on this thread, save on two more.
pub fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let profiles = options.people.profiles()?;
    let closet = match options.wear.is_empty() {
        true => Closet::default(),
        false => Closet::open()?,
    };
    let garments: Vec<&Garment> = (options.wear.iter())
        .map(|id| closet.find(id))
        .collect::<Result<_, _>>()?;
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
                while let index = next.fetch_add(1, Ordering::Relaxed)
                    && let Some(profile) = profiles.get(index)
                {
                    // Drawing stopped after an error.
                    let expression = options.expression.unwrap_or(Expression::of(profile));
                    let gaze = options.gaze.unwrap_or(Gaze::of(profile));
                    let player = match &bodies {
                        Some(bodies) => {
                            let look = Look {
                                expression,
                                gaze,
                                clothes: options.clothes.unwrap_or(Clothes::usual(profile)),
                                pose: options.pose,
                                detail,
                            };
                            let own: Vec<&Garment> = (garments.iter().copied())
                                .filter(|garment| garment.suits(profile))
                                .collect();
                            let figure = bodies.wearing(&generator, profile, look, &own);
                            let sheets: Vec<_> =
                                figure.worn.into_iter().map(|worn| worn.sheet).collect();
                            (figure.face, Some((figure.body, figure.scale, sheets)))
                        }
                        None => {
                            let face = generator.generate_with(profile, expression, gaze, detail);
                            (face, None)
                        }
                    };
                    if sender.send((index, player)).is_err() {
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
        let faces = faces;
        for (done, (index, (face, body))) in faces.iter().enumerate() {
            let model = match &body {
                Some((body, scale, sheets)) => {
                    let sheets: Vec<_> = sheets.iter().map(|sheet| &**sheet).collect();
                    renderer.load_wearing(&face, body, *scale, &sheets)
                }
                None => renderer.load(&face),
            };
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_face::Extra;

    #[test]
    fn players_are_as_wanted() {
        let wanted = Wanted {
            presentation: Some(Presentation::Feminine),
            ages: Some((18, 35)),
            skin: Some((6, 8)),
            hair: Some("box-braids".into()),
            ..Wanted::default()
        };
        let mut random = Randomizer::new(5);
        for _ in 0..20 {
            let player = wanted.player(&mut random).unwrap();
            assert_eq!(player.presentation(), Presentation::Feminine);
            assert!((18..=35).contains(&player.age()));
            assert!((5..=7).contains(&player.get(Feature::Skin)));
            assert_eq!(player.haircut_name(), Some("hair/box-braids-01"));
        }
        let nobody = Wanted {
            hair: Some("no such cut".into()),
            ..Wanted::default()
        };
        assert!(nobody.player(&mut random).is_none());
    }

    #[test]
    fn people_of_a_town_are_as_wanted() {
        let children = Wanted {
            town: true,
            ages: Some((6, 12)),
            ..Wanted::default()
        };
        let guards = Wanted {
            town: true,
            presentation: Some(Presentation::Feminine),
            trade: Some(10),
            ..Wanted::default()
        };
        let mut random = Randomizer::new(5);
        for _ in 0..20 {
            let child = children.player(&mut random).unwrap();
            assert!((6..=12).contains(&child.age()) && child.is_citizen());
            let guard = guards.player(&mut random).unwrap();
            assert_eq!(guard.extra(Extra::Trade), 10);
            assert!(!guard.is_minor());
        }
    }

    #[test]
    fn without_filters_the_faces_stay() {
        let (mut a, mut b) = (Randomizer::new(3), Randomizer::new(3));
        for _ in 0..20 {
            assert_eq!(
                Wanted::default().player(&mut a),
                Some(random_profile(&mut b))
            );
        }
    }
}
