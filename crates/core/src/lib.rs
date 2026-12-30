//! Núcleo de Dotmatrix: una Game Boy original (DMG) emulada desde cero.
//!
//! Es determinista: no consulta el reloj del sistema ni usa azar, y todo el
//! estado vive en [`GameBoy`], que se puede clonar entero.
#![forbid(unsafe_code)]

mod apu;
mod bus;
mod cartridge;
mod cpu;
mod disassembler;
mod dma;
mod interrupts;
mod joypad;
mod ppu;
mod resampler;
mod rewind;
mod serial;
mod state;
mod timer;

pub use cartridge::{BatteryError, CartridgeError};
pub use cpu::Registers;
pub use disassembler::{Instruction, disassemble};
pub use joypad::Button;
pub use resampler::Resampler;
pub use rewind::Rewind;
pub use state::StateError;

use bus::Bus;
use cartridge::Cartridge;
use cpu::Cpu;

/// Ciclos de reloj por segundo.
pub const CLOCK_HZ: u32 = 4_194_304;
/// Muestras de sonido por segundo que salen de la consola.
pub const AUDIO_HZ: u32 = CLOCK_HZ / 16;
pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;
/// Lo que dura una imagen: 154 líneas de 456 ciclos (59,73 por segundo).
pub const CYCLES_PER_FRAME: u64 = 154 * 456;

#[derive(Clone)]
pub struct GameBoy {
    cpu: Cpu,
    bus: Bus,
}

impl GameBoy {
    /// Enciende la consola con `rom` puesta, en el estado que deja el arranque original.
    pub fn new(rom: Vec<u8>) -> Result<Self, CartridgeError> {
        Ok(Self {
            cpu: Cpu::new(),
            bus: Bus::new(Cartridge::new(rom)?),
        })
    }

    /// Ejecuta una instrucción, atiende una interrupción o, si el procesador
    /// está dormido, deja pasar un ciclo de máquina.
    pub fn step(&mut self) {
        self.cpu.step(&mut self.bus);
    }

    /// Ejecuta el tiempo de una imagen y tira el sonido de la anterior.
    pub fn run_frame(&mut self) {
        self.run_frame_until(|_| false);
    }

    /// Como `run_frame`, pero se para tras la instrucción en la que `stop` diga
    /// que sí. Devuelve si se ha parado antes de tiempo.
    pub fn run_frame_until(&mut self, mut stop: impl FnMut(&Self) -> bool) -> bool {
        self.bus.clear_audio();
        let end = self.cycles() + CYCLES_PER_FRAME;
        while self.cycles() < end {
            self.step();
            if stop(self) {
                return true;
            }
        }
        false
    }

    pub fn set_button(&mut self, button: Button, pressed: bool) {
        self.bus.set_button(button, pressed);
    }

    /// Adelanta el reloj del cartucho, si lo tiene: sirve para recuperar el
    /// tiempo que la consola estuvo apagada.
    pub fn advance_clock(&mut self, seconds: u64) {
        self.bus.cartridge.advance_clock(seconds);
    }

    /// Última imagen completa, fila a fila: 0 es blanco y 3 es negro.
    pub fn frame(&self) -> &[u8] {
        self.bus.frame()
    }

    /// La imagen que se está dibujando ahora: hasta la línea actual es nueva y
    /// el resto es lo que queda de la anterior.
    pub fn drawing(&self) -> &[u8] {
        self.bus.drawing()
    }

    /// Ciclos de reloj (4,19 MHz) desde el encendido.
    pub fn cycles(&self) -> u64 {
        self.bus.cycles()
    }

    /// Sonido de la última imagen: izquierda y derecha, a [`AUDIO_HZ`]. Lleva
    /// parte constante; [`Resampler`] la quita.
    pub fn audio(&self) -> &[[i16; 2]] {
        self.bus.audio()
    }
    /// Copia de la consola entera para seguir luego en este mismo punto.
    pub fn save_state(&self) -> Vec<u8> {
        // Escribir y leer comparten código, y ese código pide poder modificar.
        state::save(&mut self.clone(), self.bus.cartridge.rom_id())
    }

    /// Vuelve a un punto guardado con [`save_state`](Self::save_state). Si da
    /// error, la consola se queda como estaba.
    pub fn load_state(&mut self, state: &[u8]) -> Result<(), StateError> {
        let mut restored = self.clone();
        state::load(&mut restored, self.bus.cartridge.rom_id(), state)?;
        *self = restored;
        Ok(())
    }

    /// Huella de la ROM, para no mezclar lo guardado con lo de otro juego.
    pub fn rom_id(&self) -> u64 {
        self.bus.cartridge.rom_id()
    }

    /// Memoria del cartucho que sobrevive al apagado, si la tiene.
    pub fn battery_ram(&self) -> Option<&[u8]> {
        self.bus.cartridge.battery_ram()
    }

    /// La partida del cartucho, en el formato `.sav` que usan los demás
    /// emuladores. `now` es la fecha en segundos desde 1970.
    pub fn battery(&self, now: u64) -> Option<Vec<u8>> {
        self.bus.cartridge.battery(now)
    }

    /// Recupera una partida y adelanta el reloj el tiempo que ha pasado.
    pub fn load_battery(&mut self, saved: &[u8], now: u64) -> Result<(), BatteryError> {
        self.bus.cartridge.load_battery(saved, now)
    }

    pub fn registers(&self) -> Registers {
        self.cpu.registers()
    }

    /// Lee la memoria sin gastar tiempo ni alterar nada.
    pub fn peek(&self, address: u16) -> u8 {
        self.bus.peek(address)
    }

    /// Bytes enviados por el puerto serie (como mucho, los primeros 64 KB).
    pub fn serial_output(&self) -> &[u8] {
        self.bus.serial_output()
    }
}

state::state!(struct GameBoy { cpu, bus });
