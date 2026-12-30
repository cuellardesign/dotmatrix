use crate::state::state;
/// Interrupciones, con el bit que ocupan en IF e IE.
#[derive(Clone, Copy)]
pub enum Interrupt {
    VBlank = 1 << 0,
    LcdStat = 1 << 1,
    Timer = 1 << 2,
    Serial = 1 << 3,
    Joypad = 1 << 4,
}

const USED_BITS: u8 = 0x1F;

/// Registros IF (pedidas) e IE (habilitadas).
#[derive(Clone)]
pub struct Interrupts {
    requested: u8,
    enabled: u8,
}

impl Interrupts {
    pub fn new() -> Self {
        Self {
            requested: Interrupt::VBlank as u8,
            enabled: 0,
        }
    }

    pub fn request(&mut self, interrupt: Interrupt) {
        self.requested |= interrupt as u8;
    }

    /// Bits de las que están pedidas y habilitadas a la vez.
    pub fn pending(&self) -> u8 {
        self.requested & self.enabled & USED_BITS
    }

    pub fn acknowledge(&mut self, bit: u32) {
        self.requested &= !(1 << bit);
    }

    pub fn read_if(&self) -> u8 {
        self.requested | !USED_BITS
    }

    pub fn write_if(&mut self, value: u8) {
        self.requested = value & USED_BITS;
    }

    pub fn read_ie(&self) -> u8 {
        self.enabled
    }

    pub fn write_ie(&mut self, value: u8) {
        self.enabled = value;
    }
}

state!(struct Interrupts { requested, enabled });
