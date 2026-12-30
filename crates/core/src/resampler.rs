use crate::{AUDIO_HZ, CLOCK_HZ};
use std::f64::consts::PI;

/// Lo que se mira a cada lado, en muestras de salida. Más es más limpio y más lento.
const REACH: f64 = 12.0;
/// Posiciones intermedias para las que se precalcula el filtro.
const PHASES: usize = 64;
/// Parte de la banda audible que se conserva entera.
const CUTOFF: f64 = 0.9;

/// Volumen de salida. Al quitar la parte constante, un salto puede llegar al
/// doble: con la mitad nunca hay que recortar los picos.
const VOLUME: f32 = 0.5;

/// Pasa el sonido de la consola (262.144 muestras por segundo) al ritmo de una
/// tarjeta de sonido, sin los pitidos que saldrían de saltarse muestras, y quita
/// la parte constante, como el condensador de salida de la consola.
///
/// No forma parte del estado de la consola: es cosa de quien la escucha.
pub struct Resampler {
    /// Muestras de entrada por cada una de salida.
    ratio: f64,
    /// `PHASES` filtros seguidos de `taps` valores.
    kernels: Vec<f32>,
    taps: usize,
    input: Vec<[f32; 2]>,
    /// Dónde cae la siguiente salida dentro de `input`.
    position: f64,
    /// Cuánto conserva el condensador en cada muestra de salida.
    charge: f32,
    capacitor: [f32; 2],
}

impl Resampler {
    pub fn new(output_hz: u32) -> Self {
        let ratio = f64::from(AUDIO_HZ) / f64::from(output_hz);
        let half = (REACH * ratio).ceil();
        let taps = 2 * half as usize;
        let kernels = (0..PHASES)
            .flat_map(|phase| kernel(taps, half, ratio, phase as f64 / PHASES as f64))
            .collect();
        // Medido en consolas reales: 0,999958 por ciclo de reloj.
        let charge = 0.999_958_f64.powf(f64::from(CLOCK_HZ) / f64::from(output_hz));
        Self {
            ratio,
            kernels,
            taps,
            input: vec![[0.0; 2]; taps],
            position: 0.0,
            charge: charge as f32,
            capacitor: [0.0; 2],
        }
    }

    /// Añade a `output` lo que dé de sí `samples`. Con `speed` algo mayor que 1
    /// sale un poco menos de sonido, y al revés: sirve para seguir el paso de la
    /// tarjeta sin cortes.
    pub fn push(&mut self, samples: &[[i16; 2]], speed: f64, output: &mut Vec<[f32; 2]>) {
        self.input.extend(
            samples
                .iter()
                .map(|sample| sample.map(|side| f32::from(side) / 32768.0 * VOLUME)),
        );
        loop {
            let start = self.position as usize;
            let Some(window) = self.input.get(start..start + self.taps) else {
                break;
            };
            let phase = (self.position.fract() * PHASES as f64) as usize;
            let kernel = &self.kernels[phase * self.taps..][..self.taps];
            let mut sums = [0.0; 2];
            for (sample, weight) in window.iter().zip(kernel) {
                sums[0] += sample[0] * weight;
                sums[1] += sample[1] * weight;
            }
            for (sum, capacitor) in sums.iter_mut().zip(&mut self.capacitor) {
                let filtered = *sum - *capacitor;
                *capacitor = *sum - filtered * self.charge;
                *sum = filtered;
            }
            output.push(sums);
            self.position += self.ratio * speed;
        }
        let used = (self.position as usize).min(self.input.len());
        self.input.drain(..used);
        self.position -= used as f64;
    }
}

/// Filtro paso bajo (seno cardinal con ventana de Blackman) desplazado `phase`.
fn kernel(taps: usize, half: f64, ratio: f64, phase: f64) -> Vec<f32> {
    let weights: Vec<f64> = (0..taps)
        .map(|tap| {
            let distance = tap as f64 - (half - 1.0) - phase;
            let x = PI * distance / ratio * CUTOFF;
            let sinc = if x == 0.0 { 1.0 } else { x.sin() / x };
            let turn = PI * distance / half;
            let window = 0.42 + 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos();
            sinc * window
        })
        .collect();
    let total: f64 = weights.iter().sum();
    weights
        .iter()
        .map(|weight| (weight / total) as f32)
        .collect()
}
