use dotmatrix_cli::{Options, USAGE, encode_png, encode_wav};
use dotmatrix_core::{GameBoy, Resampler};
use std::process::ExitCode;

const SAMPLE_RATE: u32 = 48_000;

fn main() -> ExitCode {
    match Options::parse(std::env::args().skip(1)) {
        Err(error) => {
            eprintln!("Error: {error}\n{USAGE}");
            ExitCode::from(2)
        }
        Ok(options) => match run(&options) {
            Err(error) => {
                eprintln!("Error: {error}");
                ExitCode::FAILURE
            }
            Ok(()) => ExitCode::SUCCESS,
        },
    }
}

fn run(options: &Options) -> Result<(), String> {
    let rom = std::fs::read(&options.rom)
        .map_err(|error| format!("no puedo leer {}: {error}", options.rom.display()))?;
    let mut gb = GameBoy::new(rom).map_err(|error| error.to_string())?;
    let mut resampler = Resampler::new(SAMPLE_RATE);
    let mut sound = Vec::new();
    for frame in 0..options.frames {
        for press in &options.presses {
            if frame == press.from {
                gb.set_button(press.button, true);
            } else if frame == press.from.saturating_add(press.frames) {
                gb.set_button(press.button, false);
            }
        }
        gb.run_frame();
        if options.audio.is_some() {
            resampler.push(gb.audio(), 1.0, &mut sound);
        }
    }
    println!("{} imágenes emuladas", options.frames);
    if let Some(path) = &options.capture {
        std::fs::write(path, encode_png(gb.frame(), options.scale))
            .map_err(|error| format!("no puedo escribir {}: {error}", path.display()))?;
        println!("Captura guardada en {}", path.display());
    }
    if let Some(path) = &options.audio {
        std::fs::write(path, encode_wav(&sound, SAMPLE_RATE))
            .map_err(|error| format!("no puedo escribir {}: {error}", path.display()))?;
        println!("Sonido guardado en {}", path.display());
    }
    Ok(())
}
