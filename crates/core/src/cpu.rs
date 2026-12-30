use crate::bus::Bus;
use crate::state::state;

const ZERO: u8 = 0x80;
const SUBTRACT: u8 = 0x40;
const HALF_CARRY: u8 = 0x20;
const CARRY: u8 = 0x10;

/// Los operandos de 8 bits van codificados de 0 a 7; el 6 es la memoria en HL.
const AT_HL: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registers {
    pub a: u8,
    pub f: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
}

impl Registers {
    fn bc(&self) -> u16 {
        u16::from_be_bytes([self.b, self.c])
    }

    fn de(&self) -> u16 {
        u16::from_be_bytes([self.d, self.e])
    }

    fn hl(&self) -> u16 {
        u16::from_be_bytes([self.h, self.l])
    }

    fn set_hl(&mut self, value: u16) {
        [self.h, self.l] = value.to_be_bytes();
    }

    /// Pareja de registros según los bits 4 y 5 del opcode.
    fn pair(&self, index: u8) -> u16 {
        match index {
            0 => self.bc(),
            1 => self.de(),
            2 => self.hl(),
            _ => self.sp,
        }
    }

    fn set_pair(&mut self, index: u8, value: u16) {
        match index {
            0 => [self.b, self.c] = value.to_be_bytes(),
            1 => [self.d, self.e] = value.to_be_bytes(),
            2 => self.set_hl(value),
            _ => self.sp = value,
        }
    }

    fn has(&self, flag: u8) -> bool {
        self.f & flag != 0
    }

    fn set_flags(&mut self, zero: bool, subtract: bool, half_carry: bool, carry: bool) {
        self.f = (u8::from(zero) * ZERO)
            | (u8::from(subtract) * SUBTRACT)
            | (u8::from(half_carry) * HALF_CARRY)
            | (u8::from(carry) * CARRY);
    }

    /// Condición de salto: NZ, Z, NC o C.
    fn condition(&self, index: u8) -> bool {
        match index & 3 {
            0 => !self.has(ZERO),
            1 => self.has(ZERO),
            2 => !self.has(CARRY),
            _ => self.has(CARRY),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    /// HALT: duerme hasta que haya una interrupción pendiente.
    Halted,
    /// STOP: solo la despierta un botón.
    Stopped,
    /// Opcode que no existe: la consola real se cuelga hasta apagarla.
    Locked,
}

#[derive(Clone)]
pub struct Cpu {
    regs: Registers,
    interrupts_enabled: bool,
    /// EI no actúa hasta después de la instrucción siguiente.
    enable_interrupts_next: bool,
    /// Fallo del HALT: el siguiente byte se lee sin avanzar PC.
    repeat_next_byte: bool,
    state: State,
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            regs: Registers {
                a: 0x01,
                f: 0xB0,
                b: 0x00,
                c: 0x13,
                d: 0x00,
                e: 0xD8,
                h: 0x01,
                l: 0x4D,
                sp: 0xFFFE,
                pc: 0x0100,
            },
            interrupts_enabled: false,
            enable_interrupts_next: false,
            repeat_next_byte: false,
            state: State::Running,
        }
    }

    pub fn registers(&self) -> Registers {
        self.regs
    }

    pub fn step(&mut self, bus: &mut Bus) {
        match self.state {
            State::Running | State::Halted => {}
            State::Locked => return bus.tick(),
            State::Stopped if bus.button_is_active() => self.state = State::Running,
            State::Stopped => return bus.tick_stopped(),
        }
        let opcode = bus.read(self.regs.pc);
        // Dormida, la consola lee el siguiente opcode una y otra vez; el ciclo en
        // que despierta ya vale como lectura buena.
        if self.state == State::Halted {
            if bus.interrupts.pending() == 0 {
                return;
            }
            self.state = State::Running;
        }
        // Las interrupciones se miran con el opcode ya leído: si hay una, se
        // descarta y se volverá a leer al regresar.
        if self.interrupts_enabled && bus.interrupts.pending() != 0 {
            return self.dispatch_interrupt(bus);
        }
        let just_enabled = std::mem::take(&mut self.enable_interrupts_next);
        self.interrupts_enabled |= just_enabled;
        self.advance_pc();
        self.execute(opcode, just_enabled, bus);
    }

    /// Dura 5 ciclos de máquina; el primero ya se ha ido leyendo el opcode.
    fn dispatch_interrupt(&mut self, bus: &mut Bus) {
        self.interrupts_enabled = false;
        bus.tick();
        let [high, low] = self.regs.pc.to_be_bytes();
        self.push_byte(high, bus);
        // Cuál se atiende se decide aquí: si el byte recién apilado ha pisado IE
        // y ya no queda ninguna, el procesador salta a 0000.
        let pending = bus.interrupts.pending();
        self.push_byte(low, bus);
        self.regs.pc = if pending == 0 {
            0
        } else {
            let bit = pending.trailing_zeros();
            bus.interrupts.acknowledge(bit);
            0x40 + 8 * bit as u16
        };
        bus.tick();
    }

    fn fetch(&mut self, bus: &mut Bus) -> u8 {
        let value = bus.read(self.regs.pc);
        self.advance_pc();
        value
    }

    fn advance_pc(&mut self) {
        if !std::mem::take(&mut self.repeat_next_byte) {
            self.regs.pc = self.regs.pc.wrapping_add(1);
        }
    }

    fn fetch_word(&mut self, bus: &mut Bus) -> u16 {
        let low = self.fetch(bus);
        let high = self.fetch(bus);
        u16::from_le_bytes([low, high])
    }

    fn push_byte(&mut self, value: u8, bus: &mut Bus) {
        self.regs.sp = self.regs.sp.wrapping_sub(1);
        bus.write(self.regs.sp, value);
    }

    fn push(&mut self, value: u16, bus: &mut Bus) {
        bus.tick();
        let [high, low] = value.to_be_bytes();
        self.push_byte(high, bus);
        self.push_byte(low, bus);
    }

    fn pop_byte(&mut self, bus: &mut Bus) -> u8 {
        let value = bus.read(self.regs.sp);
        self.regs.sp = self.regs.sp.wrapping_add(1);
        value
    }

    fn pop(&mut self, bus: &mut Bus) -> u16 {
        let low = self.pop_byte(bus);
        let high = self.pop_byte(bus);
        u16::from_le_bytes([low, high])
    }

    fn read_operand(&self, index: u8, bus: &mut Bus) -> u8 {
        let r = &self.regs;
        match index {
            0 => r.b,
            1 => r.c,
            2 => r.d,
            3 => r.e,
            4 => r.h,
            5 => r.l,
            AT_HL => bus.read(r.hl()),
            _ => r.a,
        }
    }

    fn write_operand(&mut self, index: u8, value: u8, bus: &mut Bus) {
        let r = &mut self.regs;
        match index {
            0 => r.b = value,
            1 => r.c = value,
            2 => r.d = value,
            3 => r.e = value,
            4 => r.h = value,
            5 => r.l = value,
            AT_HL => bus.write(r.hl(), value),
            _ => r.a = value,
        }
    }

    /// Los opcodes siguen un patrón: 2 bits de grupo, 3 de `y` y 3 de `z`.
    fn execute(&mut self, opcode: u8, just_enabled: bool, bus: &mut Bus) {
        let y = opcode >> 3 & 7;
        let z = opcode & 7;
        match opcode {
            0x76 => self.halt(just_enabled, bus),
            0x00..=0x3F => self.execute_low(opcode, y, z, bus),
            0x40..=0x7F => {
                let value = self.read_operand(z, bus);
                self.write_operand(y, value, bus);
            }
            0x80..=0xBF => {
                let value = self.read_operand(z, bus);
                self.alu(y, value);
            }
            0xC0..=0xFF => self.execute_high(opcode, y, z, bus),
        }
    }

    fn execute_low(&mut self, opcode: u8, y: u8, z: u8, bus: &mut Bus) {
        let pair = y >> 1;
        match z {
            0 => match y {
                0 => {}
                1 => {
                    let address = self.fetch_word(bus);
                    let [high, low] = self.regs.sp.to_be_bytes();
                    bus.write(address, low);
                    bus.write(address.wrapping_add(1), high);
                }
                2 => {
                    self.fetch(bus);
                    bus.reset_div();
                    self.state = State::Stopped;
                }
                _ => {
                    let offset = self.fetch(bus) as i8;
                    if y == 3 || self.regs.condition(y) {
                        bus.tick();
                        self.regs.pc = self.regs.pc.wrapping_add_signed(offset.into());
                    }
                }
            },
            1 if y & 1 == 0 => {
                let value = self.fetch_word(bus);
                self.regs.set_pair(pair, value);
            }
            1 => {
                bus.tick();
                self.add_hl(self.regs.pair(pair));
            }
            2 => {
                let address = self.indirect_address(pair);
                if opcode & 0x08 == 0 {
                    bus.write(address, self.regs.a);
                } else {
                    self.regs.a = bus.read(address);
                }
            }
            3 => {
                bus.tick();
                let step = if y & 1 == 0 { 1 } else { -1 };
                let value = self.regs.pair(pair).wrapping_add_signed(step);
                self.regs.set_pair(pair, value);
            }
            4 => {
                let value = self.read_operand(y, bus).wrapping_add(1);
                let carry = self.regs.has(CARRY);
                self.regs
                    .set_flags(value == 0, false, value & 0x0F == 0, carry);
                self.write_operand(y, value, bus);
            }
            5 => {
                let value = self.read_operand(y, bus).wrapping_sub(1);
                let carry = self.regs.has(CARRY);
                self.regs
                    .set_flags(value == 0, true, value & 0x0F == 0x0F, carry);
                self.write_operand(y, value, bus);
            }
            6 => {
                let value = self.fetch(bus);
                self.write_operand(y, value, bus);
            }
            _ => self.accumulator(y),
        }
    }

    fn execute_high(&mut self, opcode: u8, y: u8, z: u8, bus: &mut Bus) {
        match opcode {
            // RET condicional
            0xC0 | 0xC8 | 0xD0 | 0xD8 => {
                bus.tick();
                if self.regs.condition(y) {
                    self.ret(bus);
                }
            }
            0xC9 => self.ret(bus),
            0xD9 => {
                self.ret(bus);
                self.interrupts_enabled = true;
            }
            0xC2 | 0xCA | 0xD2 | 0xDA => {
                let address = self.fetch_word(bus);
                if self.regs.condition(y) {
                    bus.tick();
                    self.regs.pc = address;
                }
            }
            0xC3 => {
                self.regs.pc = self.fetch_word(bus);
                bus.tick();
            }
            0xE9 => self.regs.pc = self.regs.hl(),
            0xC4 | 0xCC | 0xD4 | 0xDC => {
                let address = self.fetch_word(bus);
                if self.regs.condition(y) {
                    self.call(address, bus);
                }
            }
            0xCD => {
                let address = self.fetch_word(bus);
                self.call(address, bus);
            }
            0xC1 | 0xD1 | 0xE1 => {
                let value = self.pop(bus);
                self.regs.set_pair(y >> 1, value);
            }
            0xF1 => {
                let [a, f] = self.pop(bus).to_be_bytes();
                self.regs.a = a;
                // Los cuatro bits bajos de F no existen.
                self.regs.f = f & 0xF0;
            }
            0xC5 | 0xD5 | 0xE5 => self.push(self.regs.pair(y >> 1), bus),
            0xF5 => self.push(u16::from_be_bytes([self.regs.a, self.regs.f]), bus),
            0xE0 => {
                let low = self.fetch(bus);
                bus.write(0xFF00 | u16::from(low), self.regs.a);
            }
            0xF0 => {
                let low = self.fetch(bus);
                self.regs.a = bus.read(0xFF00 | u16::from(low));
            }
            0xE2 => bus.write(0xFF00 | u16::from(self.regs.c), self.regs.a),
            0xF2 => self.regs.a = bus.read(0xFF00 | u16::from(self.regs.c)),
            0xEA => {
                let address = self.fetch_word(bus);
                bus.write(address, self.regs.a);
            }
            0xFA => {
                let address = self.fetch_word(bus);
                self.regs.a = bus.read(address);
            }
            0xE8 => {
                let value = self.sp_plus_offset(bus);
                bus.tick();
                bus.tick();
                self.regs.sp = value;
            }
            0xF8 => {
                let value = self.sp_plus_offset(bus);
                bus.tick();
                self.regs.set_hl(value);
            }
            0xF9 => {
                bus.tick();
                self.regs.sp = self.regs.hl();
            }
            0xCB => self.execute_cb(bus),
            0xF3 => {
                self.interrupts_enabled = false;
                self.enable_interrupts_next = false;
            }
            0xFB => self.enable_interrupts_next = true,
            _ if z == 6 => {
                let value = self.fetch(bus);
                self.alu(y, value);
            }
            _ if z == 7 => self.call(u16::from(y) * 8, bus),
            _ => self.state = State::Locked,
        }
    }

    /// Segunda tabla: rotaciones y operaciones con un solo bit.
    fn execute_cb(&mut self, bus: &mut Bus) {
        let opcode = self.fetch(bus);
        let y = opcode >> 3 & 7;
        let z = opcode & 7;
        let value = self.read_operand(z, bus);
        let result = match opcode >> 6 {
            0 => self.rotate(y, value),
            1 => {
                let carry = self.regs.has(CARRY);
                self.regs
                    .set_flags(value & (1 << y) == 0, false, true, carry);
                return;
            }
            2 => value & !(1 << y),
            _ => value | 1 << y,
        };
        self.write_operand(z, result, bus);
    }

    fn halt(&mut self, just_enabled: bool, bus: &Bus) {
        if bus.interrupts.pending() == 0 {
            self.state = State::Halted;
        } else if just_enabled {
            // EI + HALT con algo pendiente: se atiende y se vuelve al propio HALT.
            self.regs.pc = self.regs.pc.wrapping_sub(1);
        } else if !self.interrupts_enabled {
            self.repeat_next_byte = true;
        }
    }

    fn ret(&mut self, bus: &mut Bus) {
        self.regs.pc = self.pop(bus);
        bus.tick();
    }

    fn call(&mut self, address: u16, bus: &mut Bus) {
        self.push(self.regs.pc, bus);
        self.regs.pc = address;
    }

    /// BC, DE, HL+ o HL-.
    fn indirect_address(&mut self, pair: u8) -> u16 {
        let hl = self.regs.hl();
        match pair {
            0 => self.regs.bc(),
            1 => self.regs.de(),
            2 => {
                self.regs.set_hl(hl.wrapping_add(1));
                hl
            }
            _ => {
                self.regs.set_hl(hl.wrapping_sub(1));
                hl
            }
        }
    }

    fn add_hl(&mut self, value: u16) {
        let hl = self.regs.hl();
        let (result, carry) = hl.overflowing_add(value);
        let half_carry = (hl & 0x0FFF) + (value & 0x0FFF) > 0x0FFF;
        let zero = self.regs.has(ZERO);
        self.regs.set_flags(zero, false, half_carry, carry);
        self.regs.set_hl(result);
    }

    /// El acarreo se calcula con el byte bajo, aunque el desplazamiento tenga signo.
    fn sp_plus_offset(&mut self, bus: &mut Bus) -> u16 {
        let offset = self.fetch(bus);
        let sp = self.regs.sp;
        let low = sp as u8;
        let half_carry = (low & 0x0F) + (offset & 0x0F) > 0x0F;
        let carry = low.checked_add(offset).is_none();
        self.regs.set_flags(false, false, half_carry, carry);
        sp.wrapping_add_signed((offset as i8).into())
    }

    /// ADD, ADC, SUB, SBC, AND, XOR, OR y CP sobre A.
    fn alu(&mut self, operation: u8, value: u8) {
        let a = self.regs.a;
        let carry_in = u8::from(matches!(operation, 1 | 3) && self.regs.has(CARRY));
        match operation {
            0 | 1 => {
                let sum = u16::from(a) + u16::from(value) + u16::from(carry_in);
                let half_carry = (a & 0x0F) + (value & 0x0F) + carry_in > 0x0F;
                self.regs.a = sum as u8;
                self.regs
                    .set_flags(self.regs.a == 0, false, half_carry, sum > 0xFF);
            }
            2 | 3 | 7 => {
                let result = a.wrapping_sub(value).wrapping_sub(carry_in);
                let half_carry = a & 0x0F < (value & 0x0F) + carry_in;
                let carry = u16::from(a) < u16::from(value) + u16::from(carry_in);
                self.regs.set_flags(result == 0, true, half_carry, carry);
                if operation != 7 {
                    self.regs.a = result;
                }
            }
            _ => {
                self.regs.a = match operation {
                    4 => a & value,
                    5 => a ^ value,
                    _ => a | value,
                };
                self.regs
                    .set_flags(self.regs.a == 0, false, operation == 4, false);
            }
        }
    }

    /// RLC, RRC, RL, RR, SLA, SRA, SWAP y SRL.
    fn rotate(&mut self, operation: u8, value: u8) -> u8 {
        let carry_in = u8::from(self.regs.has(CARRY));
        let (result, carry) = match operation {
            0 => (value.rotate_left(1), value & 0x80),
            1 => (value.rotate_right(1), value & 0x01),
            2 => (value << 1 | carry_in, value & 0x80),
            3 => (value >> 1 | carry_in << 7, value & 0x01),
            4 => (value << 1, value & 0x80),
            5 => (value >> 1 | value & 0x80, value & 0x01),
            6 => (value.rotate_left(4), 0),
            _ => (value >> 1, value & 0x01),
        };
        self.regs.set_flags(result == 0, false, false, carry != 0);
        result
    }

    /// RLCA, RRCA, RLA, RRA, DAA, CPL, SCF y CCF.
    fn accumulator(&mut self, operation: u8) {
        let zero = self.regs.has(ZERO);
        let carry = self.regs.has(CARRY);
        match operation {
            0..=3 => {
                self.regs.a = self.rotate(operation, self.regs.a);
                self.regs.f &= !ZERO;
            }
            4 => self.decimal_adjust(),
            5 => {
                self.regs.a = !self.regs.a;
                self.regs.f |= SUBTRACT | HALF_CARRY;
            }
            6 => self.regs.set_flags(zero, false, false, true),
            _ => self.regs.set_flags(zero, false, false, !carry),
        }
    }

    /// Corrige A para que una suma o resta en decimal codificado salga bien.
    fn decimal_adjust(&mut self) {
        let a = self.regs.a;
        let subtract = self.regs.has(SUBTRACT);
        let mut carry = self.regs.has(CARRY);
        let mut adjust = 0;
        if self.regs.has(HALF_CARRY) || (!subtract && a & 0x0F > 0x09) {
            adjust |= 0x06;
        }
        if carry || (!subtract && a > 0x99) {
            adjust |= 0x60;
            carry = true;
        }
        self.regs.a = if subtract {
            a.wrapping_sub(adjust)
        } else {
            a.wrapping_add(adjust)
        };
        self.regs
            .set_flags(self.regs.a == 0, subtract, false, carry);
    }
}

state!(struct Registers { a, f, b, c, d, e, h, l, sp, pc });

state!(
    enum State {
        Running,
        Halted,
        Stopped,
        Locked,
    }
);

state!(struct Cpu { regs, interrupts_enabled, enable_interrupts_next, repeat_next_byte, state });
