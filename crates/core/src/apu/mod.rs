//! Sonido: cuatro canales que se mezclan en estéreo.

mod channels;

use crate::AUDIO_HZ;
use crate::state::state;
use channels::{Noise, Pulse, Sweep, Wave};

/// El secuenciador (512 Hz) sale de este bit del contador de DIV.
const SEQUENCER_BIT: u16 = 1 << 12;
/// Ciclos de máquina que se suman en cada muestra.
const TICKS_PER_SAMPLE: u8 = 4;
/// Lleva la mezcla más fuerte posible (4 canales a 15, volumen 8, 4 ciclos)
/// casi al tope de 16 bits.
const GAIN: i16 = 16;
/// Si nadie recoge el sonido, no se guarda más de un segundo.
const MAX_SAMPLES: usize = AUDIO_HZ as usize;
const POWER: u8 = 0x80;

#[derive(Clone)]
pub struct Apu {
    powered: bool,
    /// Lo escrito en FF10..FF26, para poder leerlo.
    registers: [u8; 0x17],
    pulse_1: Pulse,
    sweep: Sweep,
    pulse_2: Pulse,
    wave: Wave,
    noise: Noise,
    /// Próximo paso del secuenciador, de 0 a 7.
    sequencer_step: u8,
    sequencer_was_high: bool,
    /// Muestra a medio sumar.
    sum: [i16; 2],
    summed: u8,
    samples: Vec<[i16; 2]>,
}

impl Apu {
    /// Como queda tras el pitido del arranque original.
    pub fn new() -> Self {
        let mut registers = [0; 0x17];
        registers[..5].copy_from_slice(&[0x80, 0x80, 0xF3, 0xC1, 0x07]);
        registers[0x14..0x16].copy_from_slice(&[0x77, 0xF3]);
        Self {
            powered: true,
            registers,
            pulse_1: Pulse::after_boot(),
            sweep: Sweep::new(0x80),
            pulse_2: Pulse::new(),
            wave: Wave::new(),
            noise: Noise::new(),
            sequencer_step: 0,
            sequencer_was_high: false,
            sum: [0; 2],
            summed: 0,
            samples: Vec::new(),
        }
    }

    pub fn samples(&self) -> &[[i16; 2]] {
        &self.samples
    }

    pub fn clear_samples(&mut self) {
        self.samples.clear();
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self, counter: u16) {
        let is_high = counter & SEQUENCER_BIT != 0;
        if self.sequencer_was_high && !is_high && self.powered {
            self.run_sequencer();
        }
        self.sequencer_was_high = is_high;

        self.pulse_1.tick();
        self.pulse_2.tick();
        self.wave.tick();
        self.noise.tick();
        self.mix();
    }

    fn run_sequencer(&mut self) {
        let step = self.sequencer_step;
        self.sequencer_step = (step + 1) & 7;
        if step.is_multiple_of(2) {
            self.pulse_1.tick_length();
            self.pulse_2.tick_length();
            self.wave.tick_length();
            self.noise.tick_length();
        }
        if step == 2 || step == 6 {
            self.sweep.tick(&mut self.pulse_1);
        }
        if step == 7 {
            self.pulse_1.tick_envelope();
            self.pulse_2.tick_envelope();
            self.noise.tick_envelope();
        }
    }

    fn mix(&mut self) {
        let [volume, panning] = [self.registers[0x14], self.registers[0x15]];
        let levels = [
            self.pulse_1.level(),
            self.pulse_2.level(),
            self.wave.level(),
            self.noise.level(),
        ];
        // La mitad alta de cada registro es la izquierda.
        for (sum, shift) in self.sum.iter_mut().zip([4, 0]) {
            let mixed: i16 = levels
                .iter()
                .enumerate()
                .filter(|(channel, _)| panning >> shift >> channel & 1 != 0)
                .map(|(_, level)| level)
                .sum();
            *sum += mixed * (i16::from(volume >> shift & 0x07) + 1);
        }
        self.summed += 1;
        if self.summed >= TICKS_PER_SAMPLE {
            if self.samples.len() < MAX_SAMPLES {
                self.samples.push(self.sum.map(|sum| sum * GAIN));
            }
            self.sum = [0; 2];
            self.summed = 0;
        }
    }

    pub fn read(&self, address: u16) -> u8 {
        match address {
            0xFF26 => {
                let channels = [
                    self.pulse_1.on,
                    self.pulse_2.on,
                    self.wave.on,
                    self.noise.on,
                ];
                channels
                    .iter()
                    .enumerate()
                    .fold(0x70 | u8::from(self.powered) << 7, |value, (bit, &on)| {
                        value | u8::from(on) << bit
                    })
            }
            0xFF10..=0xFF25 => {
                self.registers[usize::from(address - 0xFF10)] | unreadable_bits(address)
            }
            0xFF30..=0xFF3F => self.wave.read_ram(usize::from(address - 0xFF30)),
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0xFF26 => return self.write_power(value & POWER != 0),
            0xFF30..=0xFF3F => {
                return self.wave.write_ram(usize::from(address - 0xFF30), value);
            }
            0xFF27..=0xFF2F => return,
            _ => {}
        }
        // Apagado solo se pueden cambiar las duraciones.
        match address {
            0xFF11 => self.pulse_1.write_length(value),
            0xFF16 => self.pulse_2.write_length(value),
            0xFF1B => self.wave.write_length(value),
            0xFF20 => self.noise.write_length(value),
            _ => {}
        }
        if !self.powered {
            return;
        }
        self.registers[usize::from(address - 0xFF10)] = value;
        let idle_next = !self.sequencer_step.is_multiple_of(2);
        match address {
            0xFF10 => self.sweep.write(value, &mut self.pulse_1),
            0xFF11 => self.pulse_1.write_duty(value),
            0xFF12 => self.pulse_1.write_envelope(value),
            0xFF13 => self.pulse_1.write_frequency_low(value),
            0xFF14 => {
                if self.pulse_1.write_control(value, idle_next) {
                    self.sweep.trigger(&mut self.pulse_1);
                }
            }
            0xFF16 => self.pulse_2.write_duty(value),
            0xFF17 => self.pulse_2.write_envelope(value),
            0xFF18 => self.pulse_2.write_frequency_low(value),
            0xFF19 => {
                self.pulse_2.write_control(value, idle_next);
            }
            0xFF1A => self.wave.write_dac(value),
            0xFF1C => self.wave.write_volume(value),
            0xFF1D => self.wave.write_frequency_low(value),
            0xFF1E => self.wave.write_control(value, idle_next),
            0xFF21 => self.noise.write_envelope(value),
            0xFF22 => self.noise.write_frequency(value),
            0xFF23 => self.noise.write_control(value, idle_next),
            _ => {}
        }
    }

    fn write_power(&mut self, on: bool) {
        if self.powered && !on {
            self.registers = [0; 0x17];
            self.pulse_1.power_off();
            self.sweep = Sweep::new(0);
            self.pulse_2.power_off();
            self.wave.power_off();
            self.noise.power_off();
        } else if !self.powered && on {
            self.sequencer_step = 0;
        }
        self.powered = on;
    }
}

/// Bits que siempre se leen como 1, porque no existen o son de solo escritura.
fn unreadable_bits(address: u16) -> u8 {
    match address {
        0xFF10 => 0x80,
        0xFF11 | 0xFF16 => 0x3F,
        0xFF12 | 0xFF17 | 0xFF21 | 0xFF22 | 0xFF24 | 0xFF25 => 0x00,
        0xFF14 | 0xFF19 | 0xFF1E | 0xFF23 => 0xBF,
        0xFF1A => 0x7F,
        0xFF1C => 0x9F,
        _ => 0xFF,
    }
}

state!(struct Apu { powered, registers, pulse_1, sweep, pulse_2, wave, noise, sequencer_step, sequencer_was_high, sum, summed } skip { samples });
