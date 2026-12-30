use crate::interrupts::{Interrupt, Interrupts};
use crate::state::state;

/// El reloj serie (8192 Hz) sale de este bit del contador de DIV.
const CLOCK_BIT: u16 = 1 << 8;
/// Tope de lo que se guarda, para no crecer sin fin con un juego que insista.
const MAX_OUTPUT: usize = 64 * 1024;

const START: u8 = 0x80;
const INTERNAL_CLOCK: u8 = 0x01;

/// Puerto serie sin nada enchufado: lo que sale se apunta y lo que entra son unos.
#[derive(Clone)]
pub struct Serial {
    data: u8,
    control: u8,
    bits_left: u8,
    clock_was_high: bool,
    output: Vec<u8>,
}

impl Serial {
    pub fn new() -> Self {
        Self {
            data: 0,
            control: 0,
            bits_left: 0,
            clock_was_high: false,
            output: Vec::new(),
        }
    }

    pub fn tick(&mut self, counter: u16, interrupts: &mut Interrupts) {
        let clock_is_high = counter & CLOCK_BIT != 0;
        let falling = self.clock_was_high && !clock_is_high;
        self.clock_was_high = clock_is_high;
        if !falling || self.bits_left == 0 {
            return;
        }
        self.data = self.data << 1 | 1;
        self.bits_left -= 1;
        if self.bits_left == 0 {
            self.control &= !START;
            interrupts.request(Interrupt::Serial);
        }
    }

    pub fn read_data(&self) -> u8 {
        self.data
    }

    pub fn write_data(&mut self, value: u8) {
        self.data = value;
    }

    pub fn read_control(&self) -> u8 {
        self.control | 0x7E
    }

    pub fn write_control(&mut self, value: u8) {
        self.control = value;
        // Con reloj externo no hay quien marque el ritmo: la transferencia espera.
        self.bits_left = 0;
        if value & START != 0 && value & INTERNAL_CLOCK != 0 {
            self.bits_left = 8;
            if self.output.len() < MAX_OUTPUT {
                self.output.push(self.data);
            }
        }
    }

    pub fn output(&self) -> &[u8] {
        &self.output
    }
}

state!(struct Serial { data, control, bits_left, clock_was_high } skip { output });
