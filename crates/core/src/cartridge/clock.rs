use crate::CLOCK_HZ;
use crate::state::state;

const DAY_HIGH: u8 = 0x01;
const HALTED: u8 = 0x40;
const OVERFLOW: u8 = 0x80;

/// Segundos, minutos, horas, día (8 bits) y banderas: noveno bit del día,
/// parado y desbordado.
pub type Registers = [u8; 5];

const USED_BITS: Registers = [0x3F, 0x3F, 0x1F, 0xFF, HALTED | OVERFLOW | DAY_HIGH];
/// Al cabo de 512 días la cuenta vuelve a empezar.
const FULL_TURN: u64 = 512 * 86_400;

/// Reloj del MBC3. Avanza con el tiempo emulado, nunca con el del sistema; quien
/// use el núcleo puede adelantarlo para recuperar el rato que estuvo apagado.
#[derive(Clone)]
pub struct Clock {
    running: Registers,
    /// Copia congelada, que es la que lee el programa.
    latched: Registers,
    latch_armed: bool,
    cycles: u32,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            running: [0; 5],
            latched: [0; 5],
            latch_armed: false,
            cycles: 0,
        }
    }

    /// Avanza un ciclo de máquina.
    pub fn tick(&mut self) {
        if self.is_halted() {
            return;
        }
        self.cycles += 4;
        if self.cycles == CLOCK_HZ {
            self.cycles = 0;
            self.next_second();
        }
    }

    pub fn advance(&mut self, seconds: u64) {
        if self.is_halted() {
            return;
        }
        // Dar más de dos vueltas no cambia nada: así una fecha absurda no tarda.
        let seconds = if seconds < 2 * FULL_TURN {
            seconds
        } else {
            FULL_TURN + seconds % FULL_TURN
        };
        for _ in 0..seconds {
            self.next_second();
        }
    }

    /// Lo que corre y lo que está congelado, para guardarlo.
    pub fn registers(&self) -> [Registers; 2] {
        [self.running, self.latched]
    }

    pub fn set_registers(&mut self, [running, latched]: [Registers; 2]) {
        for register in 0..5 {
            self.running[register] = running[register] & USED_BITS[register];
            self.latched[register] = latched[register] & USED_BITS[register];
        }
    }

    pub fn read(&self, register: u8) -> u8 {
        self.latched[usize::from(register)]
    }

    pub fn write(&mut self, register: u8, value: u8) {
        let register = usize::from(register);
        let value = value & USED_BITS[register];
        self.running[register] = value;
        self.latched[register] = value;
        if register == 0 {
            self.cycles = 0;
        }
    }

    /// Escribir un 0 y después un 1 congela la hora para leerla con calma.
    pub fn write_latch(&mut self, value: u8) {
        if self.latch_armed && value == 1 {
            self.latched = self.running;
        }
        self.latch_armed = value == 0;
    }

    fn is_halted(&self) -> bool {
        self.running[4] & HALTED != 0
    }

    fn next_second(&mut self) {
        let [seconds, minutes, hours, day, flags] = &mut self.running;
        // Si alguien escribió un valor imposible, como 61, el contador sigue
        // hasta agotar sus bits y vuelve a 0 sin arrastrar.
        *seconds = (*seconds + 1) & 0x3F;
        if *seconds != 60 {
            return;
        }
        *seconds = 0;
        *minutes = (*minutes + 1) & 0x3F;
        if *minutes != 60 {
            return;
        }
        *minutes = 0;
        *hours = (*hours + 1) & 0x1F;
        if *hours != 24 {
            return;
        }
        *hours = 0;
        *day = day.wrapping_add(1);
        if *day == 0 {
            if *flags & DAY_HIGH != 0 {
                *flags |= OVERFLOW;
            }
            *flags ^= DAY_HIGH;
        }
    }
}

state!(struct Clock { running, latched, latch_armed, cycles });
