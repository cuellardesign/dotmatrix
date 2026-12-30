use crate::common::rom_with;
use dotmatrix_core::{AUDIO_HZ, GameBoy, Resampler};
use std::f64::consts::TAU;

/// Enciende el sonido, escribe los registros pedidos (FFxx, valor) y espera.
fn playing(registers: &[(u8, u8)]) -> GameBoy {
    let on = [(0x26, 0x00), (0x26, 0x80), (0x24, 0x77), (0x25, 0xFF)];
    let mut code: Vec<u8> = on
        .iter()
        .chain(registers)
        .flat_map(|&(register, value)| [0x3E, value, 0xE0, register])
        .collect();
    code.extend([0x18, 0xFE]);
    let mut gb = GameBoy::new(rom_with(&code, &[])).unwrap();
    gb.run_frame();
    gb
}

fn record(gb: &mut GameBoy, frames: u32) -> Vec<[i16; 2]> {
    let mut samples = Vec::new();
    for _ in 0..frames {
        gb.run_frame();
        samples.extend_from_slice(gb.audio());
    }
    samples
}

/// Tono del canal 1 a 512 Hz.
const TONE: [(u8, u8); 4] = [(0x11, 0x80), (0x12, 0xF0), (0x13, 0x00), (0x14, 0x87)];

fn loudness(samples: &[[i16; 2]], side: usize) -> i32 {
    let values = samples.iter().map(|sample| i32::from(sample[side]));
    values.clone().max().unwrap() - values.min().unwrap()
}

#[test]
fn audio_lasts_as_long_as_the_frame() {
    let mut gb = playing(&TONE);
    let start = gb.cycles();
    let samples = record(&mut gb, 100).len() as u64;
    assert!((gb.cycles() - start).div_ceil(16).abs_diff(samples) <= 1);
}

#[test]
fn square_channel_has_the_right_pitch() {
    let samples = record(&mut playing(&TONE), 60);
    let rises = samples
        .windows(2)
        .filter(|w| w[0][0] < 0 && w[1][0] > 0)
        .count();
    // 60 imágenes son 1,0046 segundos.
    assert!((513..=516).contains(&rises), "{rises}");
}

#[test]
fn panning_sends_each_channel_to_its_side() {
    let mut registers = TONE.to_vec();
    registers.push((0x25, 0x10));
    let samples = record(&mut playing(&registers), 2);
    assert!(loudness(&samples, 0) > 1000);
    assert_eq!(loudness(&samples, 1), 0);
}

#[test]
fn powered_off_is_silent() {
    let mut registers = TONE.to_vec();
    registers.push((0x26, 0x00));
    let samples = record(&mut playing(&registers), 2);
    assert!(!samples.is_empty() && samples.iter().all(|&sample| sample == [0, 0]));
}

#[test]
fn envelope_fades_the_note() {
    let mut registers = TONE.to_vec();
    // Baja un escalón cada 1/64 de segundo: en 15 escalones se apaga.
    registers[1] = (0x12, 0xF1);
    let mut gb = playing(&registers);
    let start = loudness(&record(&mut gb, 2), 0);
    let middle = loudness(&record(&mut gb, 6), 0);
    record(&mut gb, 8);
    let end = loudness(&record(&mut gb, 2), 0);
    assert!(
        start > middle && middle > 0 && end == 0,
        "{start} {middle} {end}"
    );
}

/// Pasa un tono puro por el conversor y mide su volumen a la salida.
fn resampled(frequency: f64, offset: f64) -> (usize, f32, f32) {
    let input: Vec<[i16; 2]> = (0..AUDIO_HZ)
        .map(|i| {
            let phase = TAU * frequency * f64::from(i) / f64::from(AUDIO_HZ);
            [(offset + 8000.0 * phase.sin()) as i16; 2]
        })
        .collect();
    let mut output = Vec::new();
    let mut resampler = Resampler::new(48_000);
    for chunk in input.chunks(4000) {
        resampler.push(chunk, 1.0, &mut output);
    }
    let settled = &output[output.len() / 2..];
    let peak = settled.iter().fold(0.0_f32, |peak, s| peak.max(s[0].abs()));
    let mean = settled.iter().map(|s| s[0]).sum::<f32>() / settled.len() as f32;
    // A la salida todo va a la mitad, para dejar sitio a los picos.
    (output.len(), peak * 2.0 * 32768.0 / 8000.0, mean)
}

#[test]
fn resampler_keeps_what_is_heard_and_nothing_else() {
    let (length, volume, _) = resampled(1000.0, 0.0);
    assert!(length.abs_diff(48_000) < 20, "{length}");
    assert!((0.97..1.03).contains(&volume), "{volume}");
    // Por encima de lo que cabe a 48 kHz tiene que desaparecer: si no, se
    // convierte en un pitido que no estaba en el juego.
    let (_, ultrasound, _) = resampled(31_000.0, 0.0);
    assert!(ultrasound < 0.01, "{ultrasound}");
}

#[test]
fn resampler_removes_the_constant_part() {
    let (_, volume, mean) = resampled(1000.0, 12_000.0);
    assert!(mean.abs() < 0.002, "{mean}");
    assert!((0.95..1.05).contains(&volume), "{volume}");
}

#[test]
fn resampler_can_change_speed_a_little() {
    let input = vec![[0; 2]; AUDIO_HZ as usize];
    let mut output = Vec::new();
    Resampler::new(48_000).push(&input, 1.005, &mut output);
    assert!(output.len().abs_diff(47_761) < 20, "{}", output.len());
}

#[test]
fn the_loudest_jump_does_not_clip() {
    let mut output = Vec::new();
    let mut resampler = Resampler::new(48_000);
    for level in [30_720, -30_720, 30_720] {
        resampler.push(&vec![[level; 2]; AUDIO_HZ as usize / 4], 1.0, &mut output);
    }
    let peak = output
        .iter()
        .flatten()
        .fold(0.0_f32, |peak, side| peak.max(side.abs()));
    assert!((0.8..1.1).contains(&peak), "{peak}");
}
