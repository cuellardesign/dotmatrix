//! Piezas de la herramienta de consola: opciones y capturas en PNG.
#![forbid(unsafe_code)]

use dotmatrix_core::{Button, SCREEN_HEIGHT, SCREEN_WIDTH};
use std::io::Cursor;
use std::path::PathBuf;

pub const USAGE: &str = "Uso: dotmatrix-cli juego.gb [--frames 600] [--captura salida.png] [--escala 1] [--botones 300:start,400:a:20] [--audio salida.wav]";

/// Grises de los cuatro tonos, del blanco al negro.
const GRAYS: [u8; 4] = [0xFF, 0xAA, 0x55, 0x00];
const MAX_SCALE: usize = 16;

/// Un botón pulsado desde la imagen `from` y durante `frames` imágenes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    pub button: Button,
    pub from: u32,
    pub frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub rom: PathBuf,
    /// Imágenes que se emulan antes de la captura.
    pub frames: u32,
    pub capture: Option<PathBuf>,
    /// Lado de cada píxel en la captura.
    pub scale: usize,
    pub presses: Vec<Press>,
    /// Dónde grabar el sonido.
    pub audio: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut rom = None;
        let mut frames = 600;
        let mut capture = None;
        let mut scale = 1;
        let mut presses = Vec::new();
        let mut audio = None;
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or(format!("falta el valor de {arg}"));
            match arg.as_str() {
                "--frames" => {
                    frames = value()?
                        .parse()
                        .map_err(|_| "--frames necesita un número".to_string())?;
                }
                "--captura" => capture = Some(PathBuf::from(value()?)),
                "--audio" => audio = Some(PathBuf::from(value()?)),
                "--escala" => {
                    scale = value()?
                        .parse()
                        .ok()
                        .filter(|scale| (1..=MAX_SCALE).contains(scale))
                        .ok_or(format!("--escala va de 1 a {MAX_SCALE}"))?;
                }
                "--botones" => {
                    presses = value()?
                        .split(',')
                        .map(|text| {
                            parse_press(text).ok_or(format!(
                                "--botones no entiende «{text}»: es imagen:botón[:duración]"
                            ))
                        })
                        .collect::<Result<_, _>>()?;
                }
                _ if arg.starts_with("--") => return Err(format!("no conozco la opción {arg}")),
                _ if rom.is_none() => rom = Some(PathBuf::from(arg)),
                _ => return Err(format!("sobra «{arg}»: solo se admite una ROM")),
            }
        }
        Ok(Self {
            rom: rom.ok_or("falta el archivo de la ROM")?,
            frames,
            capture,
            scale,
            presses,
            audio,
        })
    }
}

fn parse_press(text: &str) -> Option<Press> {
    const DEFAULT_FRAMES: u32 = 6;
    let mut parts = text.split(':');
    let from = parts.next()?.parse().ok()?;
    let button = match parts.next()? {
        "derecha" => Button::Right,
        "izquierda" => Button::Left,
        "arriba" => Button::Up,
        "abajo" => Button::Down,
        "a" => Button::A,
        "b" => Button::B,
        "select" => Button::Select,
        "start" => Button::Start,
        _ => return None,
    };
    let frames = match parts.next() {
        Some(frames) => frames.parse().ok()?,
        None => DEFAULT_FRAMES,
    };
    parts.next().is_none().then_some(Press {
        button,
        from,
        frames,
    })
}

/// Sonido estéreo de -1 a 1, como WAV de 16 bits.
pub fn encode_wav(samples: &[[f32; 2]], sample_rate: u32) -> Vec<u8> {
    const BYTES_PER_SAMPLE: u32 = 4;
    let size = samples.len() as u32 * BYTES_PER_SAMPLE;
    let mut wav = Vec::with_capacity(44 + size as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    // Sin comprimir, dos canales.
    wav.extend([1, 0, 2, 0]);
    wav.extend(sample_rate.to_le_bytes());
    wav.extend((sample_rate * BYTES_PER_SAMPLE).to_le_bytes());
    wav.extend([BYTES_PER_SAMPLE as u8, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for side in samples.iter().flatten() {
        // La conversión recorta sola lo que se pasa.
        wav.extend(((side * 32768.0) as i16).to_le_bytes());
    }
    wav
}

/// Convierte una imagen de tonos 0 a 3 en un PNG de grises.
pub fn encode_png(frame: &[u8], scale: usize) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(frame.len() * scale * scale);
    for row in frame.chunks(SCREEN_WIDTH) {
        let wide: Vec<u8> = row
            .iter()
            .flat_map(|&shade| std::iter::repeat_n(GRAYS[usize::from(shade & 3)], scale))
            .collect();
        for _ in 0..scale {
            pixels.extend_from_slice(&wide);
        }
    }
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut output,
        (SCREEN_WIDTH * scale) as u32,
        (SCREEN_HEIGHT * scale) as u32,
    );
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .expect("escribir un PNG en memoria no falla");
    output
}

/// Lee un PNG que solo use los cuatro grises y lo devuelve como tonos 0 a 3.
pub fn decode_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader.output_buffer_size().ok_or("PNG demasiado grande")?;
    let mut pixels = vec![0; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    pixels[..info.buffer_size()]
        .chunks(info.color_type.samples())
        .map(|pixel| {
            GRAYS
                .iter()
                .position(|gray| *gray == pixel[0])
                .map(|shade| shade as u8)
                .ok_or(format!("tono inesperado: {:02X}", pixel[0]))
        })
        .collect()
}
