use crate::interrupts::{Interrupt, Interrupts};
use crate::state::state;

/// Valor del contador interno cuando el arranque original cede el control. Lo
/// fija `boot_div` de Mooneye: DIV sube justo 56 ciclos después.
const COUNTER_AFTER_BOOT: u16 = 0xABC8;

/// Qué le pasa a TIMA tras desbordarse: vale 0 durante un ciclo de máquina y
/// en el siguiente se recarga desde TMA.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reload {
    Idle,
    Pending,
    Reloading,
}

/// DIV es la mitad alta de un contador de 16 bits, y TIMA sube cada vez que un
/// bit de ese contador pasa de 1 a 0. De ahí salen sus rarezas: escribir en DIV
/// o en TAC también puede provocar ese flanco.
#[derive(Clone)]
pub struct Timer {
    counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    reload: Reload,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            counter: COUNTER_AFTER_BOOT,
            tima: 0,
            tma: 0,
            tac: 0,
            reload: Reload::Idle,
        }
    }

    /// Avanza un ciclo de máquina (4 de reloj).
    pub fn tick(&mut self, interrupts: &mut Interrupts) {
        self.reload = match self.reload {
            Reload::Pending => {
                self.tima = self.tma;
                interrupts.request(Interrupt::Timer);
                Reload::Reloading
            }
            Reload::Idle | Reload::Reloading => Reload::Idle,
        };
        self.change(|timer| timer.counter = timer.counter.wrapping_add(4));
    }

    pub fn counter(&self) -> u16 {
        self.counter
    }

    pub fn read_div(&self) -> u8 {
        (self.counter >> 8) as u8
    }

    pub fn reset_div(&mut self) {
        self.change(|timer| timer.counter = 0);
    }

    pub fn read_tima(&self) -> u8 {
        self.tima
    }

    pub fn write_tima(&mut self, value: u8) {
        // En pleno ciclo de recarga manda TMA y la escritura se pierde.
        if self.reload != Reload::Reloading {
            self.tima = value;
            self.reload = Reload::Idle;
        }
    }

    pub fn read_tma(&self) -> u8 {
        self.tma
    }

    pub fn write_tma(&mut self, value: u8) {
        self.tma = value;
        if self.reload == Reload::Reloading {
            self.tima = value;
        }
    }

    pub fn read_tac(&self) -> u8 {
        self.tac | 0xF8
    }

    pub fn write_tac(&mut self, value: u8) {
        self.change(|timer| timer.tac = value & 0x07);
    }

    /// Aplica un cambio y sube TIMA si ha hecho caer la señal.
    fn change(&mut self, apply: impl FnOnce(&mut Self)) {
        let before = self.signal();
        apply(self);
        if before && !self.signal() {
            let (tima, overflow) = self.tima.overflowing_add(1);
            self.tima = tima;
            if overflow {
                self.reload = Reload::Pending;
            }
        }
    }

    fn signal(&self) -> bool {
        let bit = match self.tac & 0x03 {
            0 => 9,
            1 => 3,
            2 => 5,
            _ => 7,
        };
        self.tac & 0x04 != 0 && self.counter & (1 << bit) != 0
    }
}

state!(
    enum Reload {
        Idle,
        Pending,
        Reloading,
    }
);

state!(struct Timer { counter, tima, tma, tac, reload });
