use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::dma::Dma;
use crate::interrupts::Interrupts;
use crate::joypad::{Button, Joypad};
use crate::ppu::Ppu;
use crate::serial::Serial;
use crate::state::state;
use crate::timer::Timer;

/// Todo lo que cuelga del procesador. Cada acceso suyo a memoria dura un ciclo
/// de máquina, y en ese ciclo avanza el resto de la consola.
#[derive(Clone)]
pub struct Bus {
    pub cartridge: Cartridge,
    work_ram: [u8; 0x2000],
    high_ram: [u8; 0x7F],
    joypad: Joypad,
    timer: Timer,
    serial: Serial,
    dma: Dma,
    ppu: Ppu,
    apu: Apu,
    pub interrupts: Interrupts,
    cycles: u64,
}

impl Bus {
    pub fn new(cartridge: Cartridge) -> Self {
        Self {
            cartridge,
            work_ram: [0; 0x2000],
            high_ram: [0; 0x7F],
            joypad: Joypad::new(),
            timer: Timer::new(),
            serial: Serial::new(),
            dma: Dma::new(),
            ppu: Ppu::new(),
            apu: Apu::new(),
            interrupts: Interrupts::new(),
            cycles: 0,
        }
    }

    /// Deja pasar un ciclo de máquina (4 de reloj).
    pub fn tick(&mut self) {
        self.cycles += 4;
        self.timer.tick(&mut self.interrupts);
        self.cartridge.tick();
        self.serial.tick(self.timer.counter(), &mut self.interrupts);
        self.apu.tick(self.timer.counter());
        if let Some(transfer) = self.dma.tick() {
            let value = self.peek(transfer.source);
            self.ppu.copy_sprite_byte(transfer.index, value);
        }
        self.ppu.tick(self.dma.is_active(), &mut self.interrupts);
    }

    /// Con STOP se para todo menos el reloj del cartucho, que tiene su pila.
    pub fn tick_stopped(&mut self) {
        self.cycles += 4;
        self.cartridge.tick();
    }

    pub fn read(&mut self, address: u16) -> u8 {
        self.tick();
        // Lo que está usando la pantalla o la copia DMA se lee como FF.
        let available = match address {
            0x8000..=0x9FFF => self.ppu.can_read_video(),
            0xFE00..=0xFEFF => self.ppu.can_read_sprites() && !self.dma.is_active(),
            _ => true,
        };
        if available { self.peek(address) } else { 0xFF }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        self.tick();
        match address {
            0x0000..=0x7FFF => self.cartridge.write_rom(address, value),
            0x8000..=0x9FFF => self.ppu.write_video(address, value),
            0xA000..=0xBFFF => self.cartridge.write_ram(address, value),
            0xC000..=0xFDFF => self.work_ram[usize::from(address & 0x1FFF)] = value,
            0xFE00..=0xFE9F if !self.dma.is_active() => self.ppu.write_sprites(address, value),
            0xFE00..=0xFEFF => {}
            0xFF00..=0xFF7F => self.write_io(address, value),
            0xFF80..=0xFFFE => self.high_ram[usize::from(address - 0xFF80)] = value,
            0xFFFF => self.interrupts.write_ie(value),
        }
    }

    /// Lee lo que hay de verdad, sin gastar tiempo y sin mirar si está ocupado.
    pub fn peek(&self, address: u16) -> u8 {
        match address {
            0x0000..=0x7FFF => self.cartridge.read_rom(address),
            0x8000..=0x9FFF => self.ppu.peek_video(address),
            0xA000..=0xBFFF => self.cartridge.read_ram(address),
            0xC000..=0xFDFF => self.work_ram[usize::from(address & 0x1FFF)],
            0xFE00..=0xFE9F => self.ppu.peek_sprites(address),
            0xFEA0..=0xFEFF => 0,
            0xFF00..=0xFF7F => self.read_io(address),
            0xFF80..=0xFFFE => self.high_ram[usize::from(address - 0xFF80)],
            0xFFFF => self.interrupts.read_ie(),
        }
    }

    pub fn reset_div(&mut self) {
        self.timer.reset_div();
    }

    pub fn set_button(&mut self, button: Button, pressed: bool) {
        self.joypad.set(button, pressed, &mut self.interrupts);
    }

    pub fn button_is_active(&self) -> bool {
        self.joypad.is_active()
    }

    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    pub fn serial_output(&self) -> &[u8] {
        self.serial.output()
    }

    pub fn audio(&self) -> &[[i16; 2]] {
        self.apu.samples()
    }

    pub fn clear_audio(&mut self) {
        self.apu.clear_samples();
    }

    pub fn frame(&self) -> &[u8] {
        self.ppu.frame()
    }

    pub fn drawing(&self) -> &[u8] {
        self.ppu.canvas()
    }

    fn read_io(&self, address: u16) -> u8 {
        match address {
            0xFF00 => self.joypad.read(),
            0xFF01 => self.serial.read_data(),
            0xFF02 => self.serial.read_control(),
            0xFF04 => self.timer.read_div(),
            0xFF05 => self.timer.read_tima(),
            0xFF06 => self.timer.read_tma(),
            0xFF07 => self.timer.read_tac(),
            0xFF0F => self.interrupts.read_if(),
            0xFF10..=0xFF3F => self.apu.read(address),
            0xFF46 => self.dma.read(),
            0xFF40..=0xFF4B => self.ppu.read_register(address),
            // Aquí no hay nada en una Game Boy original.
            _ => 0xFF,
        }
    }

    fn write_io(&mut self, address: u16, value: u8) {
        match address {
            0xFF00 => self.joypad.write(value, &mut self.interrupts),
            0xFF01 => self.serial.write_data(value),
            0xFF02 => self.serial.write_control(value),
            0xFF04 => self.timer.reset_div(),
            0xFF05 => self.timer.write_tima(value),
            0xFF06 => self.timer.write_tma(value),
            0xFF07 => self.timer.write_tac(value),
            0xFF0F => self.interrupts.write_if(value),
            0xFF10..=0xFF3F => self.apu.write(address, value),
            0xFF46 => self.dma.write(value),
            0xFF40..=0xFF4B => {
                self.ppu
                    .write_register(address, value, &mut self.interrupts);
            }
            _ => {}
        }
    }
}

state!(struct Bus { cartridge, work_ram, high_ram, joypad, timer, serial, dma, ppu, apu, interrupts, cycles });
