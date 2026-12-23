//! Face generator: a window to edit faces, and a command to make many.

mod batch;
mod editor;
mod files;

use std::process::ExitCode;

use bevy_face::face_core::{MAX_AGE, MIN_AGE};
use bevy_face::{Camera, Expression, Gaze, Kit, Lighting, Presentation, Rgb};
use body_core::{Clothes, Pose};

const HELP: &str = "\
Usage:
  face-app                 open the editor
  face-app batch [options] make portraits without a window

Batch options:
  --count <number>   random faces to make (100)
  --seed <number>    same number, same faces (1)
  --team <players>   one squad with the same kit instead, up to 40 players
  --presentation <p> masculine, feminine or neutral (any)
  --age <years>      one age or a range, such as 18-35 (mostly young)
  --skin <tones>     from 1, the fairest, to 8, or a range such as 1-4 (any)
  --hair <cut>       beginning of the name of the haircut, such as short or
                     box-braids-01, or shaved (any)
  --colors <a,b>     colors of the shirt and its details, such as 1d4ed8,facc15
  --codes <file>     make the faces of a file with one code per line instead
  --size <pixels>    side of the pictures (512)
  --lighting <place> studio, passport, stadium, daylight, overcast or sunset (studio)
  --expression <e>   neutral, alert, soft, focused, smile, angry, sad or tired (varied)
  --gaze <direction> ahead, left, right, up or down (mostly ahead)
  --turn <degrees>   turn around the head; 0 is the front (22)
  --zoom <factor>    0.6 to 1.4 (1)
  --lens <factor>    0.5 is a close wide lens, 2 a telephoto lens (1)
  --body <yes|no>    the whole player instead of a portrait (no)
  --clothes <which>  kit or street, with --body yes (kit)
  --pose <pose>      standing, ready, waving, celebrating, talking, walking,
                     running, sprinting, jumping or guarding, with --body yes (standing)
  --output <folder>  where to save them (portraits)";

/// `18-35`, or `18` for a range of one, within what there is.
fn range<T>(name: &str, text: &str, (least, most): (T, T)) -> Result<(T, T), String>
where
    T: Copy + PartialOrd + std::fmt::Display + std::str::FromStr,
{
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    match (first.parse(), last.parse()) {
        (Ok(first), Ok(last)) if least <= first && first <= last && last <= most => {
            Ok((first, last))
        }
        _ => Err(format!("{name}: not from {least} to {most}: {text}")),
    }
}

fn color(text: &str) -> Option<Rgb> {
    let text = text.strip_prefix('#').unwrap_or(text);
    let plain = text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    let value = u32::from_str_radix(text, 16).ok();
    value.filter(|_| plain).map(Rgb)
}

fn batch_options(arguments: &[String]) -> Result<batch::Options, String> {
    let mut options = batch::Options {
        output: "portraits".into(),
        size: 512,
        count: 100,
        seed: 1,
        team: None,
        wanted: batch::Wanted::default(),
        codes: None,
        lighting: Lighting::default(),
        camera: Camera::default(),
        expression: None,
        gaze: None,
        body: false,
        clothes: Clothes::default(),
        pose: Pose::default(),
    };
    for pair in arguments.chunks(2) {
        let [name, value] = pair else {
            return Err(format!("{} needs a value", pair[0]));
        };
        let number = || {
            value
                .parse::<u32>()
                .map_err(|_| format!("{name}: not a number: {value}"))
        };
        let decimal = || {
            value
                .parse::<f64>()
                .map_err(|_| format!("{name}: not a number: {value}"))
        };
        match name.as_str() {
            "--count" => options.count = number()? as usize,
            "--seed" => options.seed = number()?,
            "--size" => options.size = number()?,
            "--team" => {
                let players = number()? as usize;
                if !(1..=40).contains(&players) {
                    return Err("--team must be between 1 and 40".into());
                }
                options.team = Some(players);
            }
            "--presentation" => {
                options.wanted.presentation = Some(match value.as_str() {
                    "masculine" => Presentation::Masculine,
                    "feminine" => Presentation::Feminine,
                    "neutral" => Presentation::Neutral,
                    _ => return Err(format!("unknown presentation {value}")),
                });
            }
            "--age" => options.wanted.ages = Some(range(name, value, (MIN_AGE, MAX_AGE))?),
            "--skin" => options.wanted.skin = Some(range(name, value, (1, 8))?),
            "--hair" => options.wanted.hair = Some(value.clone()),
            "--colors" => {
                let pair = value.split_once(',');
                let pair = pair.and_then(|(a, b)| color(a).zip(color(b)));
                let Some((primary, secondary)) = pair else {
                    return Err(format!("--colors: not two colors: {value}"));
                };
                options.wanted.kit = Some(Kit { primary, secondary });
            }
            "--codes" => options.codes = Some(value.into()),
            "--lighting" => options.lighting = value.parse()?,
            "--expression" => {
                let found = Expression::ALL.into_iter().find(|e| e.key() == value);
                options.expression = Some(found.ok_or(format!("unknown expression {value}"))?);
            }
            "--gaze" => {
                let found = Gaze::ALL.into_iter().find(|gaze| gaze.key() == value);
                options.gaze = Some(found.ok_or(format!("unknown gaze {value}"))?);
            }
            "--turn" => options.camera.yaw = decimal()?.to_radians(),
            "--zoom" => options.camera.distance = 1.0 / decimal()?,
            "--lens" => options.camera.lens = decimal()?,
            "--body" => {
                options.body = match value.as_str() {
                    "yes" => true,
                    "no" => false,
                    _ => return Err(format!("--body: neither yes nor no: {value}")),
                }
            }
            "--clothes" => {
                let found = Clothes::ALL.into_iter().find(|c| c.key() == value);
                options.clothes = found.ok_or(format!("unknown clothes {value}"))?;
            }
            "--pose" => {
                let found = Pose::ALL.into_iter().find(|pose| pose.key() == value);
                options.pose = found.ok_or(format!("unknown pose {value}"))?;
            }
            "--output" => options.output = value.into(),
            _ => return Err(format!("unknown option {name}")),
        }
    }
    if !(16..=4096).contains(&options.size) {
        return Err("--size must be between 16 and 4096".into());
    }
    Ok(options)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        None => {
            editor::run();
            ExitCode::SUCCESS
        }
        Some("batch") => {
            let options = match batch_options(&arguments[1..]) {
                Ok(options) => options,
                Err(error) => {
                    eprintln!("{error}\n\n{HELP}");
                    return ExitCode::from(2);
                }
            };
            match batch::run(&options) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("{error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command {other}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(line: &str) -> Result<batch::Options, String> {
        let arguments: Vec<String> = line.split(' ').map(str::to_owned).collect();
        batch_options(&arguments)
    }

    #[test]
    fn filters_are_read() {
        let line = "--presentation feminine --age 18-35 --skin 1-4 --hair locs --colors 1d4ed8,#facc15 --team 25";
        let options = options(line).unwrap();
        assert_eq!(options.team, Some(25));
        assert_eq!(options.wanted.ages, Some((18, 35)));
        assert_eq!(options.wanted.skin, Some((1, 4)));
        let kit = options.wanted.kit.unwrap();
        assert_eq!((kit.primary, kit.secondary), (Rgb(0x1d4ed8), Rgb(0xfacc15)));
    }

    #[test]
    fn wrong_filters_are_explained() {
        for line in [
            "--age 35-18",
            "--age 5",
            "--skin 0-3",
            "--skin 9",
            "--colors 1d4ed8",
            "--colors +d4ed8,facc15",
            "--team 0",
            "--presentation other",
        ] {
            assert!(options(line).is_err(), "{line}");
        }
    }
}
