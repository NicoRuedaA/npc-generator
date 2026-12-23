//! Face generator: a window to edit faces, and a command to make many.

mod batch;
mod editor;
mod files;

use std::process::ExitCode;

use bevy_face::{Camera, Expression, Gaze, Lighting};
use body_core::{Clothes, Pose};

const HELP: &str = "\
Usage:
  face-app                 open the editor
  face-app batch [options] make portraits without a window

Batch options:
  --count <number>   random faces to make (100)
  --seed <number>    same number, same faces (1)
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
  --pose <pose>      standing, ready, waving, celebrating, talking, walking or
                     running, with --body yes (standing)
  --output <folder>  where to save them (portraits)";

fn batch_options(arguments: &[String]) -> Result<batch::Options, String> {
    let mut options = batch::Options {
        output: "portraits".into(),
        size: 512,
        count: 100,
        seed: 1,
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
