//! Face generator: a window to edit faces, and a command to make many.

mod batch;
mod editor;
mod files;

use std::process::ExitCode;

const HELP: &str = "\
Usage:
  face-app                 open the editor
  face-app batch [options] make portraits without a window

Batch options:
  --count <number>   random faces to make (100)
  --seed <number>    same number, same faces (1)
  --codes <file>     make the faces of a file with one code per line instead
  --size <pixels>    side of the pictures (512)
  --output <folder>  where to save them (portraits)";

fn batch_options(arguments: &[String]) -> Result<batch::Options, String> {
    let mut options = batch::Options {
        output: "portraits".into(),
        size: 512,
        count: 100,
        seed: 1,
        codes: None,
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
        match name.as_str() {
            "--count" => options.count = number()? as usize,
            "--seed" => options.seed = number()?,
            "--size" => options.size = number()?,
            "--codes" => options.codes = Some(value.into()),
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
