use crate::interrupts::{Interrupt, Interrupts};
use crate::state::state;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

impl Button {
    pub const ALL: [Self; 8] = [
        Self::Right,
        Self::Left,
        Self::Up,
        Self::Down,
        Self::A,
        Self::B,
        Self::Select,
        Self::Start,
    ];
}

const DIRECTIONS_OFF: u8 = 0x10;
const ACTIONS_OFF: u8 = 0x20;

/// El mando son dos mitades de cuatro botones que comparten cables: el programa
/// elige cuál mira. Un botón pulsado se lee como 0.
#[derive(Clone)]
pub struct Joypad {
    /// Un bit por botón, en el orden de [`Button`].
    pressed: u8,
    select: u8,
}

impl Joypad {
    pub fn new() -> Self {
        Self {
            pressed: 0,
            select: 0,
        }
    }

    pub fn set(&mut self, button: Button, pressed: bool, interrupts: &mut Interrupts) {
        self.change(interrupts, |joypad| {
            let bit = 1 << button as u8;
            if pressed {
                joypad.pressed |= bit;
            } else {
                joypad.pressed &= !bit;
            }
        });
    }

    pub fn read(&self) -> u8 {
        0xC0 | self.select | (!self.lines() & 0x0F)
    }

    pub fn write(&mut self, value: u8, interrupts: &mut Interrupts) {
        self.change(interrupts, |joypad| {
            joypad.select = value & (DIRECTIONS_OFF | ACTIONS_OFF);
        });
    }

    /// Hay algún botón pulsado en la mitad elegida.
    pub fn is_active(&self) -> bool {
        self.lines() != 0
    }

    /// Aplica un cambio y avisa si algún cable ha pasado a pulsado.
    fn change(&mut self, interrupts: &mut Interrupts, apply: impl FnOnce(&mut Self)) {
        let before = self.lines();
        apply(self);
        if self.lines() & !before != 0 {
            interrupts.request(Interrupt::Joypad);
        }
    }

    /// Los cuatro cables, con un 1 en los pulsados.
    fn lines(&self) -> u8 {
        let mut lines = 0;
        if self.select & DIRECTIONS_OFF == 0 {
            lines |= self.directions();
        }
        if self.select & ACTIONS_OFF == 0 {
            lines |= self.pressed >> 4;
        }
        lines
    }

    /// La cruceta real no deja pulsar dos direcciones opuestas, y hay juegos que
    /// se rompen si les llegan: se anulan entre sí.
    fn directions(&self) -> u8 {
        const HORIZONTAL: u8 = 0x03;
        const VERTICAL: u8 = 0x0C;
        let mut directions = self.pressed & 0x0F;
        for pair in [HORIZONTAL, VERTICAL] {
            if directions & pair == pair {
                directions &= !pair;
            }
        }
        directions
    }
}

state!(struct Joypad { pressed, select });
