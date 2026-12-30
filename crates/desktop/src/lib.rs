//! Lo que la ventana necesita y no depende de ella: escalado, ritmo,
//! botones, sonido en espera y archivos.
#![forbid(unsafe_code)]

mod files;
mod sound;

pub use files::{BatteryFile, write_atomic};
pub use sound::SoundBuffer;

use dotmatrix_core::{Button, CLOCK_HZ, CYCLES_PER_FRAME, SCREEN_HEIGHT, SCREEN_WIDTH};
use std::time::{Duration, Instant};

/// Colores en formato 0xRRGGBB.
pub struct Palette {
    /// Del tono más claro al más oscuro.
    pub shades: [u32; 4],
    pub border: u32,
}

/// Pinta la imagen centrada, con píxeles cuadrados y de tamaño entero.
pub fn draw(frame: &[u8], palette: &Palette, buffer: &mut [u32], width: usize, height: usize) {
    buffer.fill(palette.border);
    let scale = (width / SCREEN_WIDTH).min(height / SCREEN_HEIGHT);
    if scale == 0 {
        return;
    }
    let left = (width - SCREEN_WIDTH * scale) / 2;
    let top = (height - SCREEN_HEIGHT * scale) / 2;
    let image = left..left + SCREEN_WIDTH * scale;
    for (y, row) in buffer
        .chunks_exact_mut(width)
        .skip(top)
        .take(SCREEN_HEIGHT * scale)
        .enumerate()
    {
        let source = &frame[y / scale * SCREEN_WIDTH..][..SCREEN_WIDTH];
        for (pixels, &shade) in row[image.clone()].chunks_exact_mut(scale).zip(source) {
            pixels.fill(palette.shades[usize::from(shade & 3)]);
        }
    }
}

/// Marca cuándo toca cada imagen: 59,73 por segundo, vaya como vaya la pantalla.
pub struct FrameClock {
    next: Instant,
}

impl FrameClock {
    /// Imágenes que se recuperan de golpe si el ordenador se retrasa.
    const MAX_CATCH_UP: u32 = 4;

    pub fn new(now: Instant) -> Self {
        Self {
            next: now + Self::period(),
        }
    }

    fn period() -> Duration {
        Duration::from_nanos(CYCLES_PER_FRAME * 1_000_000_000 / u64::from(CLOCK_HZ))
    }

    /// Cuándo toca la siguiente.
    pub fn next(&self) -> Instant {
        self.next
    }

    /// Imágenes que ya deberían haberse emulado. Tras una parada larga no
    /// intenta recuperarlas todas.
    pub fn due(&mut self, now: Instant) -> u32 {
        let mut frames = 0;
        while self.next <= now {
            if frames == Self::MAX_CATCH_UP {
                self.next = now + Self::period();
                break;
            }
            self.next += Self::period();
            frames += 1;
        }
        frames
    }
}

#[derive(Clone, Copy)]
pub enum Source {
    Keyboard,
    Gamepad,
    Stick,
}

/// Botones pulsados desde cada sitio. Uno sigue pulsado mientras lo mantenga alguno.
#[derive(Default)]
pub struct Input {
    /// Un bit por botón y una casilla por origen.
    held: [u8; 3],
}

impl Input {
    /// Devuelve si el juego tiene que enterarse del cambio.
    pub fn set(&mut self, source: Source, button: Button, pressed: bool) -> bool {
        let before = self.is_held(button);
        let bit = 1 << button as u8;
        if pressed {
            self.held[source as usize] |= bit;
        } else {
            self.held[source as usize] &= !bit;
        }
        before != self.is_held(button)
    }

    pub fn is_held(&self, button: Button) -> bool {
        self.held.iter().any(|held| held & 1 << button as u8 != 0)
    }

    /// Suelta todo lo que venga de un origen.
    pub fn release(&mut self, source: Source) {
        self.held[source as usize] = 0;
    }
}
